use anyhow::Result;
use clap::Parser;

#[tokio::main]
async fn main() -> Result<()> {
    mesh_operator::run(mesh_operator::Args::parse()).await
}
