comparison_dir=$(dirname "$0")
cd $comparison_dir
c_compiler_dir="../rtlola2c"
interpreter_dir="../rtlola-streamir-interpreter"

echo "Building rtlola2c"
cargo build --manifest-path "$c_compiler_dir/Cargo.toml" --release
cargo build --manifest-path "$interpreter_dir/Cargo.toml" --release

cargo run -- \
  -r c-compiler -b "../target/release/rtlola2c" \
  -r optimized-c-compiler -b "../target/release/rtlola2c" \
  -r new-interpreter -b "../target/release/rtlola-streamir-interpreter" \
  $@
