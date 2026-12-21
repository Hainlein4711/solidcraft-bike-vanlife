use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step, extruded_profile, rectangle};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub style: String,
    pub offset_mm: f64,
    pub tube_diameter: f64,
    pub thickness: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        style: common::choice(
            params,
            "style",
            "offset-shift",
            &["offset-shift", "dual-side", "bar-clamp"],
        )?,
        offset_mm: common::number(params, "offset_mm", 32.0, (15.0, 80.0))?,
        tube_diameter: common::number(params, "tube_diameter", 34.9, (22.0, 60.0))?,
        thickness: common::number(params, "thickness", 6.5, (4.5, 12.0))?,
    })
}

pub fn steps(r: &Request, ox: f64) -> Vec<Step> {
    const PITCH: f64 = 64.0;
    let plate_l = if r.style == "offset-shift" {
        PITCH + r.offset_mm + 24.0
    } else {
        PITCH + 26.0
    };
    let plate_w = if r.style == "dual-side" {
        2.0 * r.offset_mm + 24.0
    } else {
        28.0
    };
    let cx = ox + plate_l * 0.5;
    let saddle_depth = 3.0;
    let z_top = r.thickness + saddle_depth;

    let mut s = Vec::new();
    let mut idx = 0_usize;

    s.extend(extruded_profile(
        idx,
        "XY",
        0.0,
        rectangle([ox, -plate_w * 0.5], [ox + plate_l, plate_w * 0.5], 6.0),
        z_top,
        0,
        true,
        "Bottle Cage Adapter",
        "union",
    ));
    idx += 1;

    // Frame tube saddle relief along bottom
    let tube_r = r.tube_diameter * 0.5;
    s.push(cylinder_step(
        0,
        false,
        "",
        [ox - common::OVERRUN, 0.0, -tube_r + saddle_depth],
        r.tube_diameter,
        plate_l + 2.0 * common::OVERRUN,
        Some([1.0, 0.0, 0.0]),
        "cut",
    ));

    // Frame mounting holes (64 mm pitch)
    let base_x0 = if r.style == "offset-shift" {
        ox + 12.0
    } else {
        cx - PITCH * 0.5
    };
    for bx in [base_x0, base_x0 + PITCH] {
        s.push(cylinder_step(
            0,
            false,
            "",
            [bx, 0.0, -common::OVERRUN],
            5.5,
            z_top + 2.0 * common::OVERRUN,
            None,
            "cut",
        ));
        s.push(cylinder_step(
            0,
            false,
            "",
            [bx, 0.0, z_top - 3.2],
            9.6,
            3.6,
            None,
            "cut",
        ));
    }

    // Cage mounting bosses (64 mm pitch)
    let boss_h = 3.5;
    let add_bosses = |s: &mut Vec<Step>, x0: f64, y: f64| {
        for x in [x0, x0 + PITCH] {
            s.push(cylinder_step(
                0,
                false,
                "",
                [x, y, z_top - 0.5],
                13.0,
                boss_h + 0.5,
                None,
                "union",
            ));
            s.push(cylinder_step(
                0,
                false,
                "",
                [x, y, -common::OVERRUN],
                5.3,
                z_top + boss_h + 2.0 * common::OVERRUN,
                None,
                "cut",
            ));
        }
    };

    match r.style.as_str() {
        "offset-shift" => add_bosses(&mut s, base_x0 + r.offset_mm, 0.0),
        "dual-side" => {
            add_bosses(&mut s, base_x0, -r.offset_mm);
            add_bosses(&mut s, base_x0, r.offset_mm);
        }
        _ => {
            // Bar clamp strap ears underneath
            let ear = Block::centred(cx, 0.0, 26.0, plate_w + 16.0, 0.0, r.thickness);
            s.push(block_step(0, false, "", &ear, "union"));
            add_bosses(&mut s, base_x0, 0.0);
        }
    }

    let _ = idx;
    s
}

pub fn reply(r: &Request, name: &str) -> Value {
    json!({
        "body": name,
        "style": r.style,
        "pitch_mm": 64.0,
    })
}
