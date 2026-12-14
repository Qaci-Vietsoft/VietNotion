use crate::dataset::DatasetSample;
use crate::error::ShieldError;
use crate::kind::PiiKind;
use crate::session::ShieldSession;
use crate::shield::PiiShield;
use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

/// Thống kê theo từng loại định danh.
#[derive(Debug, Clone, Default)]
pub struct KindMetrics {
    pub total: usize,
    pub masked: usize,
    pub leaked: usize,
}

impl KindMetrics {
    /// Tỉ lệ định danh lọt ra ngoài (0.0 ..= 1.0).
    pub fn leak_rate(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.leaked as f64 / self.total as f64
        }
    }
}

/// Báo cáo đo chất lượng lớp che định danh trên bộ dữ liệu kiểm thử.
#[derive(Debug, Clone)]
pub struct EvalReport {
    pub total_samples: usize,
    pub roundtrip_eligible: usize,
    pub roundtrip_exact: usize,
    pub per_kind: BTreeMap<PiiKind, KindMetrics>,
    pub iterations: usize,
    pub total_duration: Duration,
    pub avg_latency_per_sample: Duration,
    pub p95_latency_per_sample: Duration,
}

impl EvalReport {
    /// Tỉ lệ lọt tổng thể trên toàn bộ thực thể có nhãn.
    pub fn overall_leak_rate(&self) -> f64 {
        let total: usize = self.per_kind.values().map(|m| m.total).sum();
        let leaked: usize = self.per_kind.values().map(|m| m.leaked).sum();
        if total == 0 {
            0.0
        } else {
            leaked as f64 / total as f64
        }
    }

    /// Tỉ lệ khôi phục nguyên văn chính xác 100% phần văn bản còn lại.
    pub fn roundtrip_accuracy(&self) -> f64 {
        if self.roundtrip_eligible == 0 {
            1.0
        } else {
            self.roundtrip_exact as f64 / self.roundtrip_eligible as f64
        }
    }
}

impl fmt::Display for EvalReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "=== BÁO CÁO ĐO CHẤT LƯỢNG PII SHIELD ===")?;
        writeln!(
            f,
            "Số mẫu kiểm thử: {} (lặp {} vòng để đo độ trễ)",
            self.total_samples, self.iterations
        )?;
        writeln!(
            f,
            "Khôi phục nguyên văn chính xác: {}/{} ({:.1}%)",
            self.roundtrip_exact,
            self.roundtrip_eligible,
            self.roundtrip_accuracy() * 100.0
        )?;
        writeln!(
            f,
            "Độ trễ trung bình mỗi mẫu: {:.2} µs | P95: {:.2} µs",
            self.avg_latency_per_sample.as_secs_f64() * 1_000_000.0,
            self.p95_latency_per_sample.as_secs_f64() * 1_000_000.0
        )?;
        writeln!(f)?;
        writeln!(
            f,
            "{:<26} | {:>6} | {:>6} | {:>6} | {:>10}",
            "Loại định danh", "Tổng", "Đã che", "Lọt", "Tỉ lệ lọt"
        )?;
        writeln!(
            f,
            "{:-<26}-+-{:-<6}-+-{:-<6}-+-{:-<6}-+-{:-<10}",
            "", "", "", "", ""
        )?;
        for kind in PiiKind::ALL {
            let m = self.per_kind.get(&kind).cloned().unwrap_or_default();
            writeln!(
                f,
                "{:<26} | {:>6} | {:>6} | {:>6} | {:>9.2}%",
                kind.display_name(),
                m.total,
                m.masked,
                m.leaked,
                m.leak_rate() * 100.0
            )?;
        }
        writeln!(
            f,
            "Tỉ lệ lọt tổng thể: {:.2}%",
            self.overall_leak_rate() * 100.0
        )
    }
}

/// Chạy bộ dữ liệu kiểm thử qua `shield` trong `iterations` vòng để đo tỉ lệ lọt theo
/// từng loại, độ chính xác khôi phục và độ trễ lớp che thêm vào.
pub fn evaluate(
    shield: &PiiShield,
    samples: &[DatasetSample],
    iterations: usize,
) -> Result<EvalReport, ShieldError> {
    let iters = iterations.max(1);
    let mut per_kind: BTreeMap<PiiKind, KindMetrics> = PiiKind::ALL
        .iter()
        .map(|&k| (k, KindMetrics::default()))
        .collect();

    let mut roundtrip_eligible = 0usize;
    let mut roundtrip_exact = 0usize;

    // Vòng 1: đánh giá độ chính xác che và khôi phục.
    for sample in samples {
        let mut session = ShieldSession::new();
        let masked = shield.mask(&mut session, sample.text)?;
        let restored = shield.restore(&session, &masked)?;

        let exact_eligible = sample.entities.iter().all(|e| e.expect_exact_roundtrip);
        if exact_eligible {
            roundtrip_eligible += 1;
            if restored == sample.text {
                roundtrip_exact += 1;
            }
        }

        for entity in &sample.entities {
            let entry = per_kind.entry(entity.kind).or_default();
            entry.total += 1;
            let leaked = entity
                .forbidden_in_masked
                .iter()
                .any(|sub| masked.contains(sub));
            if leaked {
                entry.leaked += 1;
            } else {
                entry.masked += 1;
            }
        }
    }

    // Đo độ trễ che + khôi phục trên `iters` vòng.
    let mut latencies = Vec::with_capacity(samples.len() * iters);
    let total_start = Instant::now();
    for _ in 0..iters {
        for sample in samples {
            let t0 = Instant::now();
            let mut session = ShieldSession::new();
            let masked = shield.mask(&mut session, sample.text)?;
            let _restored = shield.restore(&session, &masked)?;
            latencies.push(t0.elapsed());
        }
    }
    let total_duration = total_start.elapsed();

    latencies.sort();
    let count = latencies.len().max(1);
    let sum_nanos: u128 = latencies.iter().map(|d| d.as_nanos()).sum();
    let avg_latency_per_sample = Duration::from_nanos((sum_nanos / count as u128) as u64);
    let p95_idx = ((count as f64 * 0.95).ceil() as usize)
        .saturating_sub(1)
        .min(count - 1);
    let p95_latency_per_sample = latencies[p95_idx];

    Ok(EvalReport {
        total_samples: samples.len(),
        roundtrip_eligible,
        roundtrip_exact,
        per_kind,
        iterations: iters,
        total_duration,
        avg_latency_per_sample,
        p95_latency_per_sample,
    })
}
