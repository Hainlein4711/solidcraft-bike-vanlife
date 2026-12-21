use crate::common::{self, Block, PlanError, Step, block_step, cylinder_step};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub columns: u32,
    pub rows: u32,
    pub mount_type: String,
    pub clip_diameter: f64,
    pub panel_thickness: f64,
    pub plate_thickness: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    Ok(Request {
        columns: common::integer(params, "columns", 2, (1, 4))?,
        rows: common::integer(params, "rows", 2, (1, 3))?,
        mount_type: common::choice(
            params,
            "mount_type",
            "clip-plate",
            &["clip-plate", "flashlight-clip", "gear-hook"],
        )?,
        clip_diameter: common::number(params, "clip_diameter", 26.0, (14.0, 45.0))?,
        panel_thickness: common::number(params, "panel_thickness", 3.5, (1.8, 8.0))?,
        plate_thickness: common::number(params, "plate_thickness", 4.5, (3.0, 8.0))?,
    })
}

pub fn steps(r: &Request, ox: f64) -> Vec<Step> {
    const COL_PITCH: f64 = 38.1;
    const ROW_PITCH: f64 = 25.4;

    let plate_w = f64::from(r.columns) * COL_PITCH;
    let plate_h = f64::from(r.rows) * ROW_PITCH + 8.0;
    let cx = ox + plate_w * 0.5;
    let hook_z0 = 0.0;
    let gap_z = r.panel_thickness + 0.5;
    let plate_z0 = gap_z + 3.5;
    let plate_z1 = plate_z0 + r.plate_thickness;

    let plate = Block::centred(cx, 0.0, plate_w, plate_h, plate_z0, plate_z1);
    let mut s = vec![block_step(0, true, "MOLLE Panel Mount", &plate, "union")];

    // Rear PALS hook tabs (placed on underside -Z)
    for c in 0..r.columns {
        let hx = ox + (f64::from(c) + 0.5) * COL_PITCH;
        for row in 0..r.rows.min(2) {
            let hy = -plate_h * 0.5 + 14.0 + f64::from(row) * ROW_PITCH;
            let stem = Block::centred(hx, hy, 22.0, 6.0, 3.0, plate_z0 + 0.5);
            s.push(block_step(0, false, "", &stem, "union"));
            let lip = Block::centred(hx, hy - 5.5, 22.0, 15.0, hook_z0, 3.5);
            s.push(block_step(0, false, "", &lip, "union"));
        }
    }

    match r.mount_type.as_str() {
        "flashlight-clip" => {
            let wall = 4.0;
            let out_d = r.clip_diameter + 2.0 * wall;
            let cz = plate_z1 + out_d * 0.5 - 2.0;
            s.push(cylinder_step(
                0,
                false,
                "",
                [cx, -10.0, cz],
                out_d,
                20.0,
                Some([0.0, 1.0, 0.0]),
                "union",
            ));
            s.push(cylinder_step(
                0,
                false,
                "",
                [cx, -10.5, cz],
                r.clip_diameter,
                21.0,
                Some([0.0, 1.0, 0.0]),
                "cut",
            ));
            let open = Block::centred(
                cx,
                0.0,
                r.clip_diameter * 0.65,
                22.0,
                cz + 2.0,
                cz + out_d * 0.5 + common::OVERRUN,
            );
            s.push(block_step(0, false, "", &open, "cut"));
        }
        "gear-hook" => {
            for c in 0..r.columns.min(2) {
                let hx = ox + (f64::from(c) + 0.5) * COL_PITCH;
                let base_b = Block::centred(hx, -4.0, 10.0, 16.0, plate_z1 - 0.5, plate_z1 + 14.0);
                s.push(block_step(0, false, "", &base_b, "union"));
                let tip = Block::centred(hx, 6.0, 10.0, 16.0, plate_z1 + 9.0, plate_z1 + 19.0);
                s.push(block_step(0, false, "", &tip, "union"));
            }
        }
        _ => {
            for c in 0..r.columns {
                let hx = ox + (f64::from(c) + 0.5) * COL_PITCH;
                s.push(cylinder_step(
                    0,
                    false,
                    "",
                    [hx, 0.0, plate_z0 - common::OVERRUN],
                    5.4,
                    r.plate_thickness + 2.0 * common::OVERRUN,
                    None,
                    "cut",
                ));
            }
        }
    }

    s
}

pub fn reply(r: &Request, name: &str) -> Value {
    json!({
        "body": name,
        "columns": r.columns,
        "rows": r.rows,
        "mount_type": r.mount_type,
    })
}
