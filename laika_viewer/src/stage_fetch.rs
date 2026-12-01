//! Stage deck slug aliases (`01`, `tna`, `fd`, `matrices`, ...), DOM readiness flag,
//! and browser WebAssembly async YAML/PNG deck fetcher (`decks/<slug>/index.yaml`).

#[cfg(target_arch = "wasm32")]
use laika_viewer_stage::Presentation;
#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};

#[cfg(target_arch = "wasm32")]
pub(crate) type AsyncSlot = Rc<RefCell<Option<(String, Result<Presentation, String>)>>>;

/// Resolve short interactive Stage deck aliases (`01`, `tna`, `fd`, `matrices`, ...) to folder names.
pub fn resolve_deck_slug(raw: &str) -> String {
    let t = raw.trim().trim_matches('/');
    match t.to_ascii_lowercase().as_str() {
        "" | "01" | "tna" | "one-node" => "thrust-network_analysis_one_node".to_owned(),
        "02" | "tna-geom" | "geometries" => "thrust-network_analysis_geometries".to_owned(),
        "03" | "tna-horiz" => "thrust-network_analysis_horizontal_equilibrium".to_owned(),
        "04" | "tna-methods" => "thrust-network_analysis_horizontal_methods".to_owned(),
        "05" | "tna-vert" => "thrust-network_analysis_vertical_equilibrium".to_owned(),
        "fd" => "force-density".to_owned(),
        "fd-derivation" | "derivation" => "force-density-derivation".to_owned(),
        "fd-matrices" | "matrices" => "force-density-matrices".to_owned(),
        "fd-mat" | "materialization" => "force-density-materialization".to_owned(),
        "eq" => "equilibrium".to_owned(),
        "foppl" => "foppl-spatial-joint".to_owned(),
        "foundations" => "tutorials-foundations".to_owned(),
        "interaction" => "tutorials-interaction".to_owned(),
        "systems" => "tutorials-systems".to_owned(),
        _ => t.to_owned(),
    }
}

pub(crate) fn set_dom_stage_flag(val: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(dom) = web_sys::window().and_then(|w| w.document()) {
        if let Some(c) = dom.get_element_by_id("canvas") {
            let _ = c.set_attribute("data-laika-stage-ready", val);
        }
        if let Some(link) = dom.get_element_by_id("viewer-docs") {
            let style = if val == "1" { "display:none" } else { "" };
            let _ = link.set_attribute("style", style);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = val;
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn_deck_fetch(
    slug: String,
    data_base: String,
    slot: AsyncSlot,
    ctx: egui::Context,
    now_ms: f64,
) {
    wasm_bindgen_futures::spawn_local(async move {
        let res = fetch_presentation(&slug, &data_base, now_ms).await;
        *slot.borrow_mut() = Some((slug, res));
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
async fn fetch_presentation(
    slug: &str,
    data_base: &str,
    now_ms: f64,
) -> Result<Presentation, String> {
    use crate::scene::fetch_bytes;
    use laika_viewer_stage::deck;
    let bases = [
        format!("decks/{slug}/"),
        format!("{data_base}stage/{slug}/"),
    ];
    let mut found = None;
    for b in &bases {
        if let Ok(bytes) = fetch_bytes(&format!("{b}index.yaml")).await
            && let Ok(txt) = String::from_utf8(bytes)
        {
            found = Some((b.clone(), txt));
            break;
        }
    }
    let (base, index_yaml) = found.ok_or_else(|| format!("Stage deck `{slug}` not found"))?;
    let idx = deck::index(&index_yaml)?;
    let mut chapters = Vec::with_capacity(idx.chapters.len());
    let mut pic_names = Vec::new();
    for ch in &idx.chapters {
        let bytes = fetch_bytes(&format!("{base}{ch}")).await?;
        let src = String::from_utf8(bytes).map_err(|e| format!("{ch}: {e}"))?;
        for pic in deck::pictures(&src) {
            if !pic_names.contains(&pic) {
                pic_names.push(pic);
            }
        }
        chapters.push((ch.clone(), src));
    }
    let mut pics = Vec::with_capacity(pic_names.len());
    for pic in pic_names {
        if let Ok(bytes) = fetch_bytes(&format!("{base}{pic}")).await {
            pics.push((pic, bytes));
        }
    }
    Presentation::from_sources(&index_yaml, &chapters, &pics, now_ms)
}
