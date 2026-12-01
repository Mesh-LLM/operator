//! Operator's MeshLLM plugin registration and runtime.

use anyhow::{Context, Result};
use clap::Parser;
use mesh_llm_plugin::{
    Plugin, PluginMetadata, PluginRuntime, SimplePlugin, package_manifest_json, plugin,
    plugin_server_info, web_ui, web_ui_bundle, web_ui_page,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Args {
    /// Print the manifest consumed by the MeshLLM plugin installer.
    #[arg(long)]
    print_package_manifest: bool,
}

fn operator_plugin() -> SimplePlugin {
    plugin! {
        metadata: PluginMetadata::new(
            "operator",
            VERSION,
            plugin_server_info(
                "mesh-operator",
                VERSION,
                "Operator",
                "Operator console for MeshLLM",
                None::<String>,
            ),
        ),
        web_ui: [web_ui()
            .bundle(web_ui_bundle("main", "bundle"))
            .page(
                web_ui_page("dashboard", "Operator", "dashboard", "dashboard.js")
                    .bundle_id("main")
                    .primary_placement(),
            ),
        ],
    }
}

pub async fn run(args: Args) -> Result<()> {
    let plugin = operator_plugin();
    if args.print_package_manifest {
        let manifest = plugin.manifest().context("Operator plugin manifest")?;
        println!("{}", package_manifest_json(&manifest)?);
        return Ok(());
    }

    PluginRuntime::run(plugin).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_manifest_points_to_shipped_entrypoint() {
        let manifest = operator_plugin().manifest().unwrap();
        let web_ui = manifest.web_ui.unwrap();
        let [bundle] = web_ui.bundles.as_slice() else {
            panic!("expected one UI bundle");
        };
        let [page] = web_ui.pages.as_slice() else {
            panic!("expected one Operator page");
        };

        assert_eq!(page.bundle_id, bundle.id);
        assert_eq!(page.route, "dashboard");
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(&bundle.root_path)
                .join(&page.entry_script)
                .is_file()
        );
    }
}
