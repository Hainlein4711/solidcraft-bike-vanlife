#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod airline_track_fitting;
mod bike_outfront_mount;
mod bottle_cage_adapter;
#[allow(dead_code)]
mod common;
mod host;
#[cfg(test)]
mod probe;
mod molle_panel_adapter;
mod van_tube_clamp;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::host::commands;
    use crate::{
        airline_track_fitting, bike_outfront_mount, bottle_cage_adapter, molle_panel_adapter,
        van_tube_clamp,
    };

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            run_entry(&entry, &params).map_err(|e| commands::name_field(&entry, e))
        }
    }

    fn run_entry(entry: &str, params: &str) -> Result<String, PluginError> {
        let params: Value =
            serde_json::from_str(params).map_err(|e| invalid("params", e.to_string()))?;
        common::object(&params).map_err(from_plan)?;
        let preview = params
            .get("preview")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let result = match entry {
            "bike-outfront-mount" => run_outfront(&params),
            "bottle-cage-adapter" => run_bottle_cage(&params),
            "airline-track-fitting" => run_airline(&params),
            "molle-panel-adapter" => run_molle(&params),
            "van-tube-clamp" => run_tube_clamp(&params),
            other => Err(invalid("entry", format!("unknown entry: {other}"))),
        };
        if result.is_ok() && !preview {
            let _ = commands::run("view.fit", "{}");
        }
        result
    }

    fn run_steps(steps: &[Step], mut names: Vec<String>) -> Result<Vec<String>, PluginError> {
        let mut sketches: Vec<Value> = Vec::new();
        for step in steps {
            let mut call = step.params.clone();
            common::resolve_sketch_refs(&mut call, &sketches).map_err(from_plan)?;
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.command == common::SKETCH_CREATE {
                let id = common::sketch_id(&parse(&reply)?)
                    .ok_or_else(|| invalid("reply", "sketch.create gave no sketch id"))?;
                sketches.push(id);
            }
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn origin() -> Result<f64, PluginError> {
        let measure = parse(&commands::run("inspect.measure", "{}")?)?;
        Ok(common::origin_x(&measure))
    }

    fn first(names: &[String]) -> &str {
        names.first().map(String::as_str).unwrap_or_default()
    }

    fn run_outfront(params: &Value) -> Result<String, PluginError> {
        let r = bike_outfront_mount::request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(
            &bike_outfront_mount::steps(&r, x),
            vec!["Out-Front Mount".into()],
        )?;
        Ok(bike_outfront_mount::reply(&r, first(&names)).to_string())
    }

    fn run_bottle_cage(params: &Value) -> Result<String, PluginError> {
        let r = bottle_cage_adapter::request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(
            &bottle_cage_adapter::steps(&r, x),
            vec!["Bottle Cage Adapter".into()],
        )?;
        Ok(bottle_cage_adapter::reply(&r, first(&names)).to_string())
    }

    fn run_airline(params: &Value) -> Result<String, PluginError> {
        let r = airline_track_fitting::request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(
            &airline_track_fitting::steps(&r, x),
            vec!["Airline Track Fitting".into()],
        )?;
        Ok(airline_track_fitting::reply(&r, first(&names)).to_string())
    }

    fn run_molle(params: &Value) -> Result<String, PluginError> {
        let r = molle_panel_adapter::request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(
            &molle_panel_adapter::steps(&r, x),
            vec!["MOLLE Panel Mount".into()],
        )?;
        Ok(molle_panel_adapter::reply(&r, first(&names)).to_string())
    }

    fn run_tube_clamp(params: &Value) -> Result<String, PluginError> {
        let r = van_tube_clamp::request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(
            &van_tube_clamp::steps(&r, x),
            vec!["Tube & Cup Clamp".into()],
        )?;
        Ok(van_tube_clamp::reply(&r, first(&names)).to_string())
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| v.get("created_bodies")?.get(0)?.as_str().map(str::to_owned))
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(raw: &str) -> Result<Value, PluginError> {
        serde_json::from_str(raw).map_err(|e| invalid("reply", e.to_string()))
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    export!(Plugin);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn all_entries_plan_with_defaults() {
        let p = json!({});
        assert!(!bike_outfront_mount::steps(&bike_outfront_mount::request(&p).unwrap(), 0.0).is_empty());
        assert!(!bottle_cage_adapter::steps(&bottle_cage_adapter::request(&p).unwrap(), 0.0).is_empty());
        assert!(!airline_track_fitting::steps(&airline_track_fitting::request(&p).unwrap(), 0.0).is_empty());
        assert!(!molle_panel_adapter::steps(&molle_panel_adapter::request(&p).unwrap(), 0.0).is_empty());
        assert!(!van_tube_clamp::steps(&van_tube_clamp::request(&p).unwrap(), 0.0).is_empty());
    }

    #[test]
    fn outfront_rejects_short_arm_for_wide_bar() {
        let p = json!({"bar_preset": "custom", "bar_diameter": 38.0, "arm_length": 42.0});
        assert!(bike_outfront_mount::request(&p).is_err());
    }
}
