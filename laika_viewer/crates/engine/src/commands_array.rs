//! `array.*` commands: create an instance array from an object and placements, convert identical
//! copies into one, explode it back, and get or set one copy's transform, colour or visibility.

use crate::commands_edit::target_ids;
use crate::commands_render::parse_rgba8;
use crate::commands_solids::val_to_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::Xform;
use laika_viewer_doc::Document;
use laika_viewer_model::{CopyRef, EntityId, Error, MAX_COPIES, Result, Rgba8};
use serde_json::{Value, json};

pub const P_ARRAY_CREATE: &[ParamSpec] = &[
    ParamSpec::opt(
        "id",
        "u64",
        "Source object EntityId (default: the selected one)",
    ),
    ParamSpec::opt("grid", "vec3", "Copies along X, Y, Z [nx, ny, nz]"),
    ParamSpec::opt("spacing", "vec3", "Grid step [dx, dy, dz] mm"),
    ParamSpec::opt("translations", "points", "Copy offsets [[x,y,z], ...] mm"),
    ParamSpec::opt(
        "transforms",
        "points",
        "Copy transforms: 16 column-major numbers each, mm",
    ),
    ParamSpec::opt("name", "string", "Array name"),
];
pub const P_ARRAY_IDS: &[ParamSpec] = &[
    ParamSpec::opt("ids", "ids", "EntityIds (default: the selection)"),
    ParamSpec::opt("name", "string", "Array name (convert)"),
];
pub const P_ARRAY_COPY: &[ParamSpec] = &[
    ParamSpec::req("id", "u64", "Instance array EntityId"),
    ParamSpec::req("index", "u64", "0-based copy index"),
    ParamSpec::opt(
        "transform",
        "points",
        "New copy transform: 16 column-major numbers, mm",
    ),
    ParamSpec::opt(
        "translate",
        "vec3",
        "Move the copy by [dx, dy, dz] mm (world)",
    ),
    ParamSpec::opt(
        "color",
        "string",
        "Copy colour (name, #hex, r,g,b) or `reset`",
    ),
    ParamSpec::opt("visible", "bool", "Show or hide the copy"),
    ParamSpec::opt("select", "bool", "Select only this copy"),
];

fn matrix(v: &Value) -> Result<[f64; 16]> {
    let numbers = match v.as_array() {
        Some(numbers) if numbers.len() == 16 => numbers,
        _ => return Err(Error::invalid("a transform is 16 numbers")),
    };
    let mut m = [0.0; 16];
    for (slot, x) in m.iter_mut().zip(numbers) {
        *slot = x
            .as_f64()
            .ok_or_else(|| Error::non_finite("transform entry"))?;
    }
    Ok(m)
}

fn placements(args: &Value) -> Result<Vec<[f64; 16]>> {
    let mut out = Vec::new();
    if let Some(transforms) = args.get("transforms").and_then(Value::as_array) {
        for transform in transforms {
            out.push(matrix(transform)?);
        }
        return Ok(out);
    }
    if let Some(offsets) = args.get("translations").and_then(Value::as_array) {
        for offset in offsets {
            let [x, y, z] = val_to_vec3(offset, "translation")?;
            out.push(Xform::translation(x, y, z).m);
        }
        return Ok(out);
    }
    let counts = match args.get("grid") {
        Some(grid) => val_to_vec3(grid, "grid")?,
        None => [1.0; 3],
    };
    let step = match args.get("spacing") {
        Some(spacing) => val_to_vec3(spacing, "spacing")?,
        None => [100.0; 3],
    };
    let [nx, ny, nz] = counts.map(|c| c.clamp(1.0, MAX_COPIES as f64) as usize);
    if nx.saturating_mul(ny).saturating_mul(nz) > MAX_COPIES {
        return Err(Error::out_of_bounds(format!(
            "more than {MAX_COPIES} copies"
        )));
    }
    out.reserve_exact(nx * ny * nz);
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let p = [i, j, k].map(|c| c as f64);
                out.push(Xform::translation(p[0] * step[0], p[1] * step[1], p[2] * step[2]).m);
            }
        }
    }
    Ok(out)
}

fn one_target(doc: &Document, args: &Value) -> Result<EntityId> {
    if let Some(id) = args.get("id").and_then(Value::as_u64) {
        return Ok(EntityId(id));
    }
    let selected = doc.selection.primary();
    selected.ok_or_else(|| Error::invalid("select an object or pass `id`"))
}

pub fn cmd_array_create(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let src = one_target(doc, args)?;
    let rec = doc.record(src).cloned();
    let rec = rec.ok_or_else(|| Error::not_found(format!("EntityId({}) not found", src.0)))?;
    let geo = doc.session.get_object(&rec.guid).cloned();
    let geo = geo.ok_or_else(|| Error::invalid("the source must be a plain object"))?;
    let copies = placements(args)?;
    let n = copies.len();
    let name = args.get("name").and_then(Value::as_str).unwrap_or("Array");
    let id = doc.add_instance_array_from(geo, copies, name, rec.layer)?;
    doc.selection.select_single(id, None);
    let msg = format!(
        "Created instance array #{} with {n} copies of #{}",
        id.0, src.0
    );
    Ok(CommandOutput::with_created(
        "array.create",
        msg,
        vec![id],
        json!({ "id": id.0, "copies": n }),
    ))
}

pub fn cmd_array_convert(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ids = target_ids(doc, args);
    let name = args.get("name").and_then(Value::as_str).unwrap_or("");
    let id = doc.convert_to_instance_array(&ids, name)?;
    let msg = format!(
        "Converted {} copies into instance array #{}",
        ids.len(),
        id.0
    );
    let data = json!({ "id": id.0, "copies": ids.len() });
    Ok(CommandOutput::with_created(
        "array.convert",
        msg,
        vec![id],
        data,
    ))
}

pub fn cmd_array_explode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let arrays: Vec<EntityId> = (target_ids(doc, args).into_iter())
        .filter(|&id| doc.is_instance_array(id))
        .collect();
    if arrays.is_empty() {
        return Err(Error::invalid("select an instance array to explode"));
    }
    let mut created = Vec::new();
    for id in arrays {
        created.extend(doc.explode_instance_array(id)?);
    }
    doc.selection.selected.clone_from(&created);
    let msg = format!("Exploded into {} plain copies", created.len());
    let data = json!({ "created": created.len() });
    Ok(CommandOutput::with_created(
        "array.explode",
        msg,
        created,
        data,
    ))
}

pub fn cmd_array_copy(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = args.get("id").and_then(Value::as_u64);
    let raw_index = args.get("index").and_then(Value::as_u64);
    let index = raw_index.and_then(|i| u32::try_from(i).ok());
    let (Some(id), Some(index)) = (id, index) else {
        return Err(Error::invalid("`id` and `index` are required"));
    };
    let entity = EntityId(id);
    let c = CopyRef { entity, index };
    if doc.copy_row(c).is_none() {
        return Err(Error::not_found(format!(
            "copy {index} of #{} not found",
            entity.0
        )));
    }
    if let Some(t) = args.get("transform") {
        doc.set_copy_xform(c, matrix(t)?)?;
    }
    if let Some(d) = args.get("translate") {
        let [x, y, z] = val_to_vec3(d, "translate")?;
        doc.transform_copies(&[c], &Xform::translation(x, y, z));
    }
    if let Some(raw) = args.get("color").and_then(Value::as_str) {
        let reset = raw.eq_ignore_ascii_case("reset") || raw.eq_ignore_ascii_case("default");
        let mut color = None;
        if !reset {
            let [r, g, b, a] = parse_rgba8(raw)?;
            color = Some(Rgba8::new(r, g, b, a));
        }
        doc.set_copy_color(c, color)?;
    }
    if let Some(v) = args.get("visible").and_then(Value::as_bool) {
        doc.set_copy_visible(c, v)?;
    }
    if args.get("select").and_then(Value::as_bool) == Some(true) {
        doc.selection.select_copy(c);
        doc.touch_flags();
    }
    let arr = doc
        .instance_array(entity)
        .ok_or_else(|| Error::not_found("array"))?;
    let k = index as usize;
    let data = json!({
        "id": entity.0,
        "index": index,
        "transform": arr.xform(k).map(|m| m.to_vec()),
        "world": doc.copy_world_xform(c).map(|x| x.m.to_vec()),
        "color": arr.color(k).map(|c| [c.r, c.g, c.b, c.a]),
        "visible": !arr.is_hidden(k),
    });
    let msg = format!("Copy {index} of instance array #{}", entity.0);
    Ok(CommandOutput::ok("array.copy", msg, data))
}

#[cfg(test)]
mod tests {
    use crate::{run_by_id, run_command_line};
    use laika_viewer_doc::Document;
    use serde_json::json;

    #[test]
    fn array_commands_create_edit_select_explode_and_convert_back() {
        let mut doc = Document::new();
        let src = run_command_line(&mut doc, "solid.box 40 20 10")
            .unwrap()
            .created[0];
        let p = json!({ "id": src.0, "grid": [4, 3, 1], "spacing": [50, 30, 0] });
        let arr = run_by_id(&mut doc, "array.create", &p).unwrap().created[0];
        assert_eq!(doc.instance_array(arr).unwrap().len(), 12);
        let set = json!({ "id": arr.0, "index": 5, "translate": [0, 0, 7], "color": "red", "select": true });
        let out = run_by_id(&mut doc, "array.copy", &set).unwrap();
        assert_eq!(out.data["world"][14], json!(7.0));
        assert_eq!(out.data["color"], json!([214, 54, 48, 255]));
        assert_eq!(doc.selection.copies.len(), 1);
        let hide = json!({ "id": arr.0, "index": 2, "visible": false });
        assert_eq!(
            run_by_id(&mut doc, "array.copy", &hide).unwrap().data["visible"],
            json!(false)
        );
        assert!(run_by_id(&mut doc, "array.copy", &json!({ "id": arr.0, "index": 12 })).is_err());
        run_by_id(
            &mut doc,
            "transform.move",
            &json!({ "ids": [], "delta": [0, 0, 1] }),
        )
        .ok();
        let out = run_by_id(&mut doc, "array.explode", &json!({ "ids": [arr.0] })).unwrap();
        assert_eq!((out.created.len(), doc.records.len()), (12, 13));
        let back = run_by_id(
            &mut doc,
            "array.convert",
            &json!({ "ids": out.created.iter().map(|i| i.0).collect::<Vec<_>>() }),
        );
        let back = back.unwrap().created[0];
        assert_eq!(doc.instance_array(back).unwrap().len(), 12);
        assert!(doc.undo().unwrap());
        assert_eq!(doc.records.len(), 13, "convert is one undo step");
    }
}
