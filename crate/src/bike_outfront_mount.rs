use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub bar_preset: String,
    pub bar_diameter: f64,
    pub arm_length: f64,
    pub clamp_width: f64,
    pub quarter_turn_head: bool,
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
        // Raised quarter-turn socket ring + twin bayonet tabs
        s.push(cylinder_step(
            0,
            false,
            "",
            [head_x, 0.0, arm_top],
            26.0,
            3.2,
            None,
            "union",
        ));
        let bay = Block::centred(head_x, 0.0, 31.0, 7.5, arm_top, arm_top + 3.2);
        s.push(block_step(0, false, "", &bay, "union"));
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
