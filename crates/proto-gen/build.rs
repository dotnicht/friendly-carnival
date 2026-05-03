fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_dir = "../../proto";

    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .compile_protos(
            &[
                &format!("{proto_dir}/wallet.proto"),
                &format!("{proto_dir}/balance.proto"),
                &format!("{proto_dir}/workflow.proto"),
                &format!("{proto_dir}/cex.proto"),
            ],
            &[proto_dir],
        )?;

    Ok(())
}
