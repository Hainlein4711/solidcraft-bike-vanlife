use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub tube_diameter: f64,
    pub clamp_width: f64,
    pub wall_thickness: f64,
    pub mount_style: String,
    pub cup_diameter: f64,
    pub bolt_size: String,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        tube_diameter: common::number(params, "tube_diameter", 25.0, (16.0, 65.0))?,
        clamp_width: common::number(params, "clamp_width", 22.0, (12.0, 45.0))?,
        wall_thickness: common::number(params, "wall_thickness", 4.5, (3.0, 10.0))?,
        mount_style: common::choice(
            params,
            "mount_style",
            "cup-ring",
            &["flat-base", "dual-90", "cup-ring"],
        )?,
        cup_diameter: common::number(params, "cup_diameter", 76.0, (55.0, 105.0))?,
        bolt_size: common::choice(params, "bolt_size", "m5", &["m4", "m5", "m6"])?,
    })
}

pub fn steps(r: &Request, ox: f64) -> Vec<Step> {
    let outer_d = r.tube_diameter + 2.0 * r.wall_thickness;
    let outer_r = outer_d * 0.5;
    let ear_len = 15.0;
    let cx = ox + outer_r + ear_len;
    let hy = r.clamp_width * 0.5;
    let zc = outer_r;

    let mut s = vec![cylinder_step(
        0,
        true,
        "Tube & Cup Clamp",
        [cx, -hy, zc],
        outer_d,
        r.clamp_width,
        Some([0.0, 1.0, 0.0]),
        "union",
    )];

    // Pinch ear on -X
    let ear = Block::new(
        [cx - outer_r - ear_len, -hy, zc - 9.0],
        [cx - outer_r + 4.0, hy, zc + 9.0],
    );
    s.push(block_step(0, false, "", &ear, "union"));

    match r.mount_style.as_str() {
        "cup-ring" => {
            let cup_wall = 4.0;
            let cup_out_d = r.cup_diameter + 2.0 * cup_wall;
            let cup_cx = cx + outer_r + cup_out_d * 0.5 + 4.0;
            // From under the tube: a large tube's round side is too far away at this height.
            let bridge = Block::new(
                [cx, -9.0, 0.0],
                [cup_cx - cup_out_d * 0.5 + 5.0, 9.0, r.clamp_width.min(18.0)],
            );
            s.push(block_step(0, false, "", &bridge, "union"));
            s.push(cylinder_step(
                0,
                false,
                "",
                [cup_cx, 0.0, 0.0],
                cup_out_d,
                r.clamp_width,
                None,
                "union",
            ));
            s.push(cylinder_step(
                0,
                false,
                "",
                [cup_cx, 0.0, 3.0],
                r.cup_diameter,
                r.clamp_width,
                None,
                "cut",
            ));
            s.push(cylinder_step(
                0,
                false,
                "",
                [cup_cx, 0.0, -common::OVERRUN],
                24.0,
                4.0,
                None,
                "cut",
            ));
        }
        "dual-90" => {
            let second_cx = cx + outer_d + 4.0;
            // Low enough to meet the second clamp, which is only `clamp_width` high.
            let bridge_z = (zc - 8.0).min(r.clamp_width - 16.0).max(0.0);
            let bridge = Block::new(
                [cx, -9.0, bridge_z],
                [second_cx - outer_r + 4.0, 9.0, bridge_z + 16.0],
            );
            s.push(block_step(0, false, "", &bridge, "union"));
            s.push(cylinder_step(
                0,
                false,
                "",
                [second_cx, 0.0, 0.0],
                outer_d,
                r.clamp_width,
                None,
                "union",
            ));
            s.push(cylinder_step(
                0,
                false,
                "",
                [second_cx, 0.0, -common::OVERRUN],
                r.tube_diameter,
                r.clamp_width + 2.0 * common::OVERRUN,
                None,
                "cut",
            ));
        }
        _ => {
            let foot = Block::centred(cx + outer_r + 12.0, 0.0, 28.0, r.clamp_width + 16.0, 0.0, 6.0);
            s.push(block_step(0, false, "", &foot, "union"));
            // Fills the corner between the round clamp and the foot, which do not touch by themselves.
            let web = Block::new([cx, -hy, 0.0], [cx + outer_r, hy, zc]);
            s.push(block_step(0, false, "", &web, "union"));
            for dy in [-r.clamp_width * 0.5 - 3.0, r.clamp_width * 0.5 + 3.0] {
                s.push(cylinder_step(
                    0,
                    false,
                    "",
                    [cx + outer_r + 14.0, dy, -common::OVERRUN],
                    5.4,
                    7.0,
                    None,
                    "cut",
                ));
            }
        }
    }

    // Main tube bore & pinch cut
    s.push(cylinder_step(
        0,
        false,
        "",
        [cx, -hy - common::OVERRUN, zc],
        r.tube_diameter,
        r.clamp_width + 2.0 * common::OVERRUN,
        Some([0.0, 1.0, 0.0]),
        "cut",
    ));
    let slot = Block::new(
        [cx - outer_r - ear_len - common::OVERRUN, -hy - common::OVERRUN, zc - 1.5],
        [cx - r.tube_diameter * 0.5 + 1.0, hy + common::OVERRUN, zc + 1.5],
    );
    s.push(block_step(0, false, "", &slot, "cut"));

    let bolt_d = match r.bolt_size.as_str() {
        "m4" => 4.4,
        "m6" => 6.5,
        _ => 5.5,
    };
    s.push(cylinder_step(
        0,
        false,
        "",
        [cx - outer_r - ear_len * 0.55, 0.0, zc - 9.5],
        bolt_d,
        19.0,
        None,
        "cut",
    ));

    s
}

pub fn reply(r: &Request, name: &str) -> Value {
    json!({
        "body": name,
        "tube_diameter_mm": r.tube_diameter,
        "mount_style": r.mount_style,
    })
}
