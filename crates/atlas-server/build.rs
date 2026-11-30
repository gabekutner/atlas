use std::error::Error;

use prost::Message;

fn main() -> Result<(), Box<dyn Error>> {
	let proto = "../../proto/atlas/v1/tracking.proto";
	println!("cargo:rerun-if-changed={proto}");

	let descriptors = protox::compile([proto], ["../../proto"])?;
	let mut json = pbjson_build::Builder::new();
	json.register_descriptors(&descriptors.encode_to_vec())?.build(&[".atlas"])?;

	let grpc = tonic_prost_build::configure().compile_well_known_types(true);
	grpc.extern_path(".google.protobuf", "::pbjson_types").compile_fds(descriptors)?;

	Ok(())
}
