#![allow(deprecated)]

use std::collections::HashSet;
use std::{cell::RefCell, f64::consts::PI, rc::Rc};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, KeyboardEvent};

const W: f64 = 640.0;
const H: f64 = 480.0;
// Arena box
const BX: f64 = 170.0;
const BY: f64 = 240.0;
const BW: f64 = 300.0;
const BH: f64 = 210.0;
const BOSS_Y: f64 = 130.0;

fn rnd() -> f64 {
    js_sys::Math::random()
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Title,
    Playing,
    Won,
    Lost,
}

struct Bullet {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    w: f64,
    h: f64,
}

struct Shot {
    x: f64,
    y: f64,
}

struct Game {
    phase: Phase,
    keys: HashSet<String>,
    px: f64,
    py: f64,
    hp: f64,
    inv: f64,
    boss_hp: f64,
    boss_x: f64,
    bullets: Vec<Bullet>,
    shots: Vec<Shot>,
    t: f64,
    spawn: f64,
    cd: f64,
    flash: f64,
}

impl Game {
    fn new() -> Self {
        Game {
            phase: Phase::Title,
            keys: HashSet::new(),
            px: BX + BW / 2.0,
            py: BY + BH - 30.0,
            hp: 20.0,
            inv: 0.0,
            boss_hp: 100.0,
            boss_x: W / 2.0,
            bullets: vec![],
            shots: vec![],
            t: 0.0,
            spawn: 0.0,
            cd: 0.0,
            flash: 0.0,
        }
    }

    fn reset(&mut self) {
        let keys = std::mem::take(&mut self.keys);
        *self = Game::new();
        self.keys = keys;
        self.phase = Phase::Playing;
    }

    fn down(&self, k: &str) -> bool {
        self.keys.contains(k)
    }

    fn update(&mut self, dt: f64) {
        if self.phase != Phase::Playing {
            if self.keys.remove("enter") {
                self.reset();
            }
            return;
        }

        self.t += dt;
        self.inv = (self.inv - dt).max(0.0);
        self.cd = (self.cd - dt).max(0.0);
        self.flash = (self.flash - dt).max(0.0);

        // Movement
        let speed = 190.0;
        let (mut dx, mut dy) = (0.0, 0.0);
        if self.down("arrowleft") || self.down("a") { dx -= 1.0; }
        if self.down("arrowright") || self.down("d") { dx += 1.0; }
        if self.down("arrowup") || self.down("w") { dy -= 1.0; }
        if self.down("arrowdown") || self.down("s") { dy += 1.0; }
        self.px = (self.px + dx * speed * dt).clamp(BX + 8.0, BX + BW - 8.0);
        self.py = (self.py + dy * speed * dt).clamp(BY + 8.0, BY + BH - 8.0);

        // Shooting
        if (self.down(" ") || self.down("z")) && self.cd <= 0.0 {
            self.shots.push(Shot { x: self.px, y: self.py });
            self.cd = 0.28;
        }
        for s in self.shots.iter_mut() {
            s.y -= 420.0 * dt;
        }
        self.boss_x = W / 2.0 + (self.t * 0.9).sin() * 140.0;
        let bx = self.boss_x;
        let mut hits = 0;
        self.shots.retain(|s| {
            if s.y < BOSS_Y + 40.0 && (s.x - bx).abs() < 45.0 {
                hits += 1;
                false
            } else {
                s.y > 0.0
            }
        });
        if hits > 0 {
            self.boss_hp -= 4.0 * hits as f64;
            self.flash = 0.1;
        }

        // Attack patterns, rotating every 8 seconds
        self.spawn -= dt;
        let pattern = ((self.t / 8.0) as i32) % 3;
        if self.spawn <= 0.0 {
            match pattern {
                0 => {
                    // Falling bones
                    self.bullets.push(Bullet {
                        x: BX + 10.0 + rnd() * (BW - 20.0),
                        y: BY - 30.0,
                        vx: 0.0,
                        vy: 150.0 + rnd() * 60.0,
                        w: 8.0,
                        h: 36.0,
                    });
                    self.spawn = 0.22;
                }
                1 => {
                    // Aimed blasts from the boss
                    let (sx, sy) = (self.boss_x, BOSS_Y + 40.0);
                    let a = (self.py - sy).atan2(self.px - sx);
                    for off in [-0.25, 0.0, 0.25] {
                        self.bullets.push(Bullet {
                            x: sx,
                            y: sy,
                            vx: (a + off).cos() * 170.0,
                            vy: (a + off).sin() * 170.0,
                            w: 12.0,
                            h: 12.0,
                        });
                    }
                    self.spawn = 0.9;
                }
                _ => {
                    // Sliding bones from the sides
                    let left = rnd() < 0.5;
                    self.bullets.push(Bullet {
                        x: if left { BX - 40.0 } else { BX + BW + 40.0 },
                        y: BY + 10.0 + rnd() * (BH - 20.0),
                        vx: if left { 220.0 } else { -220.0 },
                        vy: 0.0,
                        w: 40.0,
                        h: 8.0,
                    });
                    self.spawn = 0.3;
                }
            }
        }

        // Move bullets and check collisions
        for b in self.bullets.iter_mut() {
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        let (px, py) = (self.px, self.py);
        let mut dmg = 0.0;
        let inv = self.inv;
        self.bullets.retain(|b| {
            let hit = (px - b.x).abs() < b.w / 2.0 + 6.0 && (py - b.y).abs() < b.h / 2.0 + 6.0;
            if hit && inv <= 0.0 {
                dmg += 4.0;
            }
            b.x > -80.0 && b.x < W + 80.0 && b.y > -80.0 && b.y < H + 80.0
        });
        if dmg > 0.0 {
            self.hp -= dmg;
            self.inv = 1.0;
        }

        if self.boss_hp <= 0.0 {
            self.phase = Phase::Won;
        } else if self.hp <= 0.0 {
            self.phase = Phase::Lost;
        }
    }

    fn draw(&self, c: &CanvasRenderingContext2d) {
        let fill = |s: &str| c.set_fill_style(&JsValue::from_str(s));
        let stroke = |s: &str| c.set_stroke_style(&JsValue::from_str(s));
        let text = |s: &str, x: f64, y: f64| {
            let _ = c.fill_text(s, x, y);
        };

        fill("#000");
        c.fill_rect(0.0, 0.0, W, H);
        c.set_text_align("center");
        c.set_font("bold 20px monospace");

        if self.phase == Phase::Title {
            fill("#fff");
            c.set_font("bold 44px monospace");
            text("SANSASD FIGHT", W / 2.0, 190.0);
            c.set_font("18px monospace");
            text("Move: WASD / Arrows   Shoot: Space or Z", W / 2.0, 260.0);
            text("Dodge the bones. Empty the boss's HP.", W / 2.0, 290.0);
            fill("#ff0");
            text("Press ENTER to start", W / 2.0, 350.0);
            return;
        }

        // Boss
        let bx = self.boss_x;
        fill(if self.flash > 0.0 { "#f66" } else { "#fff" });
        c.begin_path();
        let _ = c.arc(bx, BOSS_Y, 38.0, 0.0, PI * 2.0);
        c.fill();
        fill("#000");
        c.begin_path();
        let _ = c.arc(bx - 14.0, BOSS_Y - 6.0, 8.0, 0.0, PI * 2.0);
        c.fill();
        c.begin_path();
        let _ = c.arc(bx + 14.0, BOSS_Y - 6.0, 8.0, 0.0, PI * 2.0);
        c.fill();
        fill("#fff");
        c.begin_path();
        let _ = c.arc(bx - 14.0, BOSS_Y - 6.0, 2.5, 0.0, PI * 2.0);
        c.fill();
        c.begin_path();
        let _ = c.arc(bx + 14.0, BOSS_Y - 6.0, 2.5, 0.0, PI * 2.0);
        c.fill();
        stroke("#000");
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(bx - 20.0, BOSS_Y + 18.0);
        c.line_to(bx + 20.0, BOSS_Y + 18.0);
        for i in 0..5 {
            let x = bx - 16.0 + i as f64 * 8.0;
            c.move_to(x, BOSS_Y + 14.0);
            c.line_to(x, BOSS_Y + 22.0);
        }
        c.stroke();

        // Boss HP bar
        fill("#444");
        c.fill_rect(W / 2.0 - 120.0, 20.0, 240.0, 14.0);
        fill("#0c0");
        c.fill_rect(W / 2.0 - 120.0, 20.0, 240.0 * (self.boss_hp.max(0.0) / 100.0), 14.0);

        // Arena
        stroke("#fff");
        c.set_line_width(4.0);
        c.stroke_rect(BX, BY, BW, BH);

        // Bullets
        fill("#fff");
        for b in &self.bullets {
            c.fill_rect(b.x - b.w / 2.0, b.y - b.h / 2.0, b.w, b.h);
        }
        // Player shots
        fill("#0ff");
        for s in &self.shots {
            c.fill_rect(s.x - 2.0, s.y - 8.0, 4.0, 12.0);
        }
        // Player soul (blinks while invincible)
        if self.inv <= 0.0 || ((self.inv * 14.0) as i32) % 2 == 0 {
            fill("#f00");
            c.save();
            let _ = c.translate(self.px, self.py);
            let _ = c.rotate(PI / 4.0);
            c.fill_rect(-6.0, -6.0, 12.0, 12.0);
            c.restore();
        }

        // Player HP
        fill("#fff");
        c.set_font("bold 16px monospace");
        c.set_text_align("left");
        text("HP", BX, BY + BH + 28.0);
        fill("#900");
        c.fill_rect(BX + 34.0, BY + BH + 14.0, 120.0, 16.0);
        fill("#ff0");
        c.fill_rect(BX + 34.0, BY + BH + 14.0, 120.0 * (self.hp.max(0.0) / 20.0), 16.0);
        fill("#fff");
        text(&format!("{:.0} / 20", self.hp.max(0.0)), BX + 164.0, BY + BH + 28.0);

        // End screens
        if self.phase == Phase::Won || self.phase == Phase::Lost {
            fill("rgba(0,0,0,0.75)");
            c.fill_rect(0.0, 0.0, W, H);
            c.set_text_align("center");
            c.set_font("bold 40px monospace");
            if self.phase == Phase::Won {
                fill("#0f0");
                text("YOU WIN!", W / 2.0, 220.0);
            } else {
                fill("#f33");
                text("YOU DIED", W / 2.0, 220.0);
            }
            fill("#ff0");
            c.set_font("18px monospace");
            text("Press ENTER to play again", W / 2.0, 270.0);
        }
    }
}

fn raf(f: &Closure<dyn FnMut(f64)>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .unwrap();
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("game")
        .unwrap()
        .dyn_into()?;
    let ctx: CanvasRenderingContext2d = canvas.get_context("2d")?.unwrap().dyn_into()?;
    let game = Rc::new(RefCell::new(Game::new()));

    {
        let g = game.clone();
        let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            let k = e.key().to_lowercase();
            if k.starts_with("arrow") || k == " " {
                e.prevent_default();
            }
            g.borrow_mut().keys.insert(k);
        });
        document.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }
    {
        let g = game.clone();
        let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            g.borrow_mut().keys.remove(&e.key().to_lowercase());
        });
        document.add_event_listener_with_callback("keyup", cb.as_ref().unchecked_ref())?;
        cb.forget();
    }

    let slot: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let slot_inner = slot.clone();
    let last = Rc::new(RefCell::new(0.0_f64));
    *slot.borrow_mut() = Some(Closure::new(move |now: f64| {
        let dt = ((now - *last.borrow()) / 1000.0).clamp(0.0, 0.05);
        *last.borrow_mut() = now;
        game.borrow_mut().update(dt);
        game.borrow().draw(&ctx);
        raf(slot_inner.borrow().as_ref().unwrap());
    }));
    raf(slot.borrow().as_ref().unwrap());
    Ok(())
}
