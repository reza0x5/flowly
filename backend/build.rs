fn main() {
    // `sqlx::migrate!` does not notice newly added files on its own.
    println!("cargo:rerun-if-changed=migrations");
}
