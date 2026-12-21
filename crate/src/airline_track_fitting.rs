use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub style: String,
    pub stud_count: u32,
    pub stud_diameter: f64,
    pub neck_width: f64,
    pub rail_lip_thickness: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        style: common::choice(
            params,
            "style",
            "tie-down-loop",
            &["tie-down-loop", "j-hook", "mount-plate"],
        )?,
        stud_count: common::integer(params, "stud_count", 2, (1, 3))?,
        stud_diameter: common::number(params, "stud_diameter", 19.0, (16.0, 21.0))?,
        neck_width: common::number(params, "neck_width", 10.0, (8.0, 12.0))?,
        rail_lip_thickness: common::number(params, "rail_lip_thickness", 4.0, (2.5, 7.0))?,
    })
}

pub fn steps(r: &Request, ox: f64) -> Vec<Step> {
    const PITCH: f64 = 25.0;
    let base_h = 4.5;
    let flange_z0 = base_h + r.rail_lip_thickness;
    let flange_h = 5.5;
    let flange_z1 = flange_z0 + flange_h;

    let body_len = f64::from(r.stud_count.saturating_sub(1)) * PITCH + r.stud_diameter + 14.0;
    let flange_w = if r.style == "mount-plate" { 34.0 } else { 22.0 };
    let cx = ox + body_len * 0.5;
    let first_stud_x = cx - f64::from(r.stud_count.saturating_sub(1)) * PITCH * 0.5;

    let flange = Block::centred(cx, 0.0, body_len, flange_w, flange_z0, flange_z1);
    let mut s = vec![block_step(0, true, "Airline Track Fitting", &flange, "union")];

    for i in 0..r.stud_count {
        let sx = first_stud_x + f64::from(i) * PITCH;
        s.push(cylinder_step(
            0,
            false,
            "",
            [sx, 0.0, 0.0],
            r.stud_diameter,
            base_h,
            None,
            "union",
        ));
        let neck = Block::centred(
            sx,
            0.0,
            r.neck_width + 2.0,
            r.neck_width,
            base_h - 0.5,
            flange_z0 + 0.5,
        );
        s.push(block_step(0, false, "", &neck, "union"));
    }

    match r.style.as_str() {
        "tie-down-loop" => {
            let arch_span = (body_len - 12.0).max(26.0);
            let leg_w = 8.0;
            let top_z = flange_z1 + 18.0;
            for dx in [-arch_span * 0.5 + leg_w * 0.5, arch_span * 0.5 - leg_w * 0.5] {
                let leg = Block::centred(cx + dx, 0.0, leg_w, 12.0, flange_z1 - 0.5, top_z);
                s.push(block_step(0, false, "", &leg, "union"));
            }
            let bridge = Block::centred(cx, 0.0, arch_span, 12.0, top_z - 7.0, top_z);
            s.push(block_step(0, false, "", &bridge, "union"));
        }
        "j-hook" => {
            let hx = cx - 9.0;
            let stem = Block::centred(hx, 0.0, 9.0, 14.0, flange_z1 - 0.5, flange_z1 + 22.0);
            let arm = Block::new(
                [hx - 4.5, -7.0, flange_z1 + 15.0],
                [cx + 18.0, 7.0, flange_z1 + 22.0],
            );
            let tip = Block::new(
                [cx + 11.0, -7.0, flange_z1 + 9.0],
                [cx + 18.0, 7.0, flange_z1 + 22.0],
            );
            s.push(block_step(0, false, "", &stem, "union"));
            s.push(block_step(0, false, "", &arm, "union"));
            s.push(block_step(0, false, "", &tip, "union"));
        }
        _ => {
            for dy in [-11.0, 11.0] {
                s.push(cylinder_step(
                    0,
                    false,
                    "",
                    [cx, dy, flange_z0 - common::OVERRUN],
                    5.4,
                    flange_h + 2.0 * common::OVERRUN,
                    None,
                    "cut",
                ));
            }
        }
    }

    // Center locking pin bore
    s.push(cylinder_step(
        0,
        false,
        "",
        [cx, 0.0, -common::OVERRUN],
        6.2,
        flange_z1 + 2.0 * common::OVERRUN,
        None,
        "cut",
    ));

    s
}

pub fn reply(r: &Request, name: &str) -> Value {
    json!({
        "body": name,
        "style": r.style,
        "stud_count": r.stud_count,
    })
}
