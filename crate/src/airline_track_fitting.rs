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
    let first_stud_x = ox + r.stud_diameter * 0.5 + 7.0;
    // The locking pin drops into the round track hole half a pitch from a stud: in the middle
    // between two, right of the middle one of three, and beside a single one, whose flange is longer.
    let pin_x = first_stud_x + PITCH * if r.stud_count == 3 { 1.5 } else { 0.5 };
    let body_len = if r.stud_count == 1 { pin_x - ox + 19.0 } else { body_len };
    let cx = ox + body_len * 0.5;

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
            let arch_span = if r.stud_count == 1 { body_len - 3.0 } else { body_len - 12.0 };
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

    // Locking pin bore
    s.push(cylinder_step(
        0,
        false,
        "",
        [pin_x, 0.0, -common::OVERRUN],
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
        "notes": ["For light gear only. A printed fitting must not secure loads or people in a moving vehicle."],
    })
}

#[cfg(test)]
mod function_tests {
    use super::*;
    use crate::probe::{Model, X, Z};

    /// The locking pin drops into the round track hole half a pitch away from every stud.
    #[test]
    fn pin_sits_between_the_studs() {
        for style in ["tie-down-loop", "j-hook", "mount-plate"] {
            for count in 1..=3 {
                for diameter in [16.0, 19.0, 21.0] {
                    let p = json!({"style": style, "stud_count": count, "stud_diameter": diameter});
                    let r = request(&p).unwrap();
                    let m = Model::new(&steps(&r, 0.0), 0);
                    // Studs are widest at z = 1; the pin bore is the only gap in the flange at mid height.
                    let studs = m.runs([-1.0, 7.0, 1.0], X, 200.0);
                    assert_eq!(studs.len(), count, "{p}");
                    let flange = 4.5 + r.rail_lip_thickness + 2.75;
                    let gaps = m.gaps([-1.0, 0.0, flange], X, 200.0);
                    assert_eq!(gaps.len(), 1, "{p}: {gaps:?}");
                    let pin = (gaps[0].0 + gaps[0].1) / 2.0;
                    let nearest = studs.iter().map(|(a, b)| ((a + b) / 2.0 - pin).abs()).fold(f64::MAX, f64::min);
                    assert!((nearest - 12.5).abs() < 0.05, "{p}: pin {nearest} mm from the nearest stud");
                    let walls = m.runs([-1.0, 0.0, flange], X, 200.0);
                    assert!(walls.iter().all(|(a, b)| b - a >= 4.0), "{p}: thin flange at the pin {walls:?}");
                    assert!(m.clear([pin - 1.0, 0.0, -1.0], Z, flange + 6.0), "{p}: pin bore blocked");
                }
            }
        }
    }
}
