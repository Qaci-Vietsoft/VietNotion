use pii_shield::dataset::synthetic_dataset;
use pii_shield::eval::evaluate;
use pii_shield::PiiShield;

fn main() {
    let shield = PiiShield::new();
    let samples = synthetic_dataset();
    match evaluate(&shield, &samples, 50) {
        Ok(report) => print!("{report}"),
        Err(err) => {
            eprintln!("Lỗi khi chạy báo cáo: {err}");
            std::process::exit(1);
        }
    }
}
