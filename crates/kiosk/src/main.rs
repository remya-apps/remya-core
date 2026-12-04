fn main() {
    if let Err(error) = remya_kiosk::run_session() {
        eprintln!("Remya Kiosk: {error}");
        std::process::exit(1);
    }
}
