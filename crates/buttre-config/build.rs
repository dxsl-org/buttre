fn main() {
    // `ui/config.lipos` -> `$OUT_DIR/config.rs` and `$OUT_DIR/lipos.rs`.
    lipos_build::compile("ui/*.lipos");
}
