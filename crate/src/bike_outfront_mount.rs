use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub bar_preset: String,
    pub bar_diameter: f64,
    pub arm_length: f64,
    pub clamp_width: f64,
    pub quarter_turn_head: bool,
    pub socket_slots: String,
    pub action_cam_under: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    let bar_preset = common::choice(
        params,
        "bar_preset",
        "31.8",
        &["31.8", "35.0", "25.4", "22.2", "custom"],
    )?;
    let bar_diameter = match bar_preset.as_str() {
        "35.0" => 35.0,
        "25.4" => 25.4,
        "22.2" => 22.2,
        "31.8" => 31.8,
        _ => common::number(params, "bar_diameter", 31.8, (18.0, 40.0))?,
    };
    let arm_length = common::number(params, "arm_length", 68.0, (42.0, 115.0))?;
    if arm_length < bar_diameter * 0.5 + 24.0 {
        return Err(common::field(
            "arm_length",
            "must extend at least 24 mm past handlebar radius",
        ));
    }
    Ok(Request {
        bar_preset,
        bar_diameter,
        arm_length,
        clamp_width: common::number(params, "clamp_width", 14.0, (10.0, 24.0))?,
        quarter_turn_head: common::boolean(params, "quarter_turn_head", true)?,
        socket_slots: common::choice(params, "socket_slots", "across", &["across", "along"])?,
        action_cam_under: common::boolean(params, "action_cam_under", true)?,
    })
}

pub fn steps(r: &Request, ox: f64) -> Vec<Step> {
    let wall = 4.5;
    let outer_d = r.bar_diameter + 2.0 * wall;
    let outer_r = outer_d * 0.5;
    let ear_len = 13.0;
    let cx = ox + outer_r + ear_len;
    let zc = outer_r;
    let hy = r.clamp_width * 0.5;

    let mut s = vec![cylinder_step(
        0,
        true,
        "Out-Front Mount",
        [cx, -hy, zc],
        outer_d,
        r.clamp_width,
        Some([0.0, 1.0, 0.0]),
        "union",
    )];

    // Pinch ear on -X
    let ear = Block::new(
        [cx - outer_r - ear_len, -hy, zc - 8.5],
        [cx - outer_r + 4.0, hy, zc + 8.5],
    );
    s.push(block_step(0, false, "", &ear, "union"));

    // Forward extension arm
    let head_x = cx + r.arm_length;
    let arm_top = zc + 5.0;
    let arm = Block::new(
        [cx + outer_r - 5.0, -7.0, arm_top - 8.0],
        [head_x, 7.0, arm_top],
    );
    s.push(block_step(0, false, "", &arm, "union"));

    // Head disc
    let disc_d = 35.0;
    s.push(cylinder_step(
        0,
        false,
        "",
        [head_x, 0.0, arm_top - 8.0],
        disc_d,
        8.0,
        None,
        "union",
    ));

    if r.quarter_turn_head {
        // Socket for a quarter-turn cleat: an opening with two entry slots, a wider cavity below the
        // lip for the lugs to turn in, and two bumps that click into the notches of the lugs.
        let (cavity_d, opening_d, slot_w) = (29.0, 25.2, 11.4);
        let (lip, cavity_h) = (1.1, 2.3);
        let z0 = arm_top - lip - cavity_h;
        let across = r.socket_slots == "across";
        let cylinder = |x: f64, y: f64, d: f64, h: f64, op: &str| cylinder_step(0, false, "", [x, y, z0], d, h, None, op);
        s.push(cylinder(head_x, 0.0, cavity_d, cavity_h, "cut"));
        s.push(cylinder(head_x, 0.0, opening_d, lip + cavity_h + common::OVERRUN, "cut"));
        // The slots end on the cavity's circle, where two boxes meet it.
        for (long, wide) in [(cavity_d - 0.1, slot_w * 0.72), (cavity_d - 2.2, slot_w)] {
            let (sx, sy) = if across { (wide, long) } else { (long, wide) };
            let slot = Block::centred(head_x, 0.0, sx, sy, z0, arm_top + common::OVERRUN);
            s.push(block_step(0, false, "", &slot, "cut"));
        }
        for side in [-1.0, 1.0] {
            let out = side * 15.6;
            let (x, y) = if across { (head_x + out, 0.0) } else { (head_x, out) };
            s.push(cylinder(x, y, 3.0, cavity_h, "union"));
        }
    }

    if r.action_cam_under {
        let fin_z0 = arm_top - 22.0;
        let fin_z1 = arm_top - 7.0;
        for dy in [-6.5, 0.0, 6.5] {
            let fin = Block::centred(head_x, dy, 15.0, 3.0, fin_z0, fin_z1);
            s.push(block_step(0, false, "", &fin, "union"));
        }
        s.push(cylinder_step(
            0,
            false,
            "",
            [head_x, -10.0, fin_z0 + 6.5],
            5.2,
            20.0,
            Some([0.0, 1.0, 0.0]),
            "cut",
        ));
    }

    // Inner handlebar bore
    s.push(cylinder_step(
        0,
        false,
        "",
        [cx, -hy - common::OVERRUN, zc],
        r.bar_diameter,
        r.clamp_width + 2.0 * common::OVERRUN,
        Some([0.0, 1.0, 0.0]),
        "cut",
    ));

    // Pinch slot
    let slot = Block::new(
        [cx - outer_r - ear_len - common::OVERRUN, -hy - common::OVERRUN, zc - 1.5],
        [cx - r.bar_diameter * 0.5 + 1.0, hy + common::OVERRUN, zc + 1.5],
    );
    s.push(block_step(0, false, "", &slot, "cut"));

    // Pinch M4 bolt bore
    s.push(cylinder_step(
        0,
        false,
        "",
        [cx - outer_r - ear_len * 0.52, 0.0, zc - 9.0],
        4.4,
        18.0,
        None,
        "cut",
    ));

    // Arm weight relief pocket
    if r.arm_length >= 56.0 {
        let relief_len = (r.arm_length - outer_r - 22.0).max(10.0);
        let relief = Block::centred(
            cx + outer_r + relief_len * 0.5 + 2.0,
            0.0,
            relief_len,
            6.0,
            arm_top - 4.0,
            arm_top + common::OVERRUN,
        );
        s.push(block_step(0, false, "", &relief, "cut"));
    }

    s
}

pub fn reply(r: &Request, name: &str) -> Value {
    json!({
        "body": name,
        "bar_diameter_mm": r.bar_diameter,
        "arm_length_mm": r.arm_length,
    })
}

#[cfg(test)]
mod function_tests {
    use super::*;
    use crate::probe::{Model, X, Y, Z};

    /// A quarter-turn cleat (neck 24.9, lugs 28.6 x 11 mm, lip gap 1.5, lugs 1.85 thick) goes in and locks.
    #[test]
    fn computer_goes_in_and_locks() {
        for slots in ["across", "along"] {
            let r = request(&json!({"socket_slots": slots})).unwrap();
            let m = Model::new(&steps(&r, 0.0), 0);
            let head_x = 31.8 / 2.0 + 4.5 + 13.0 + r.arm_length;
            let top = (31.8 / 2.0 + 4.5) + 5.0;
            let (enter, locked) = if slots == "across" { (Y, X) } else { (X, Y) };
            let at = |d: [f64; 3], out: f64, side: f64, z: f64| {
                let e = if d == X { Y } else { X };
                [head_x + d[0] * out + e[0] * side, d[1] * out + e[1] * side, z]
            };
            for s in [-1.0, 1.0] {
                for side in [-5.4, 0.0, 5.4] {
                    let out = (14.3_f64 * 14.3 - side * side).sqrt() * s;
                    // Down through the entry slot to 3.35 mm.
                    assert!(m.clear(at(enter, out, side, top - 3.34), Z, 10.0), "{slots}: cleat does not enter");
                    // Turned: the lug is free below the lip (but for the detent) and the lip is above it.
                    let inner = out * 0.95;
                    assert!(m.clear(at(locked, inner, side, top - 3.34), Z, 1.84), "{slots}: lug does not turn");
                    assert!(m.solid(at(locked, inner, side, top - 0.5)), "{slots}: nothing holds the lug");
                }
                assert!(m.solid(at(locked, 14.2 * s, 0.0, top - 2.3)), "{slots}: no detent");
            }
            for i in 0..36 {
                let a = f64::from(i) * 10.0_f64.to_radians();
                assert!(m.clear([head_x + 12.4 * a.cos(), 12.4 * a.sin(), top - 3.34], Z, 10.0));
            }
            assert!(m.solid([head_x, 0.0, top - 4.5]), "socket has a floor");
        }
    }
}
