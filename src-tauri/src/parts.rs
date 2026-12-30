//! Desktop processors and graphics cards Bolid can compare, with their average
//! gaming speed in published tests. No network: the table ships with the app,
//! so `DATA_DATE` says how old it is and the UI warns when it gets stale.
//!
//! Sources (read 2026-12-30):
//! - CPUs: Tom's Hardware CPU hierarchy (1080p, RTX 5090, 2026-11-20). Older
//!   chips come from its legacy tables, put on the same scale through chips
//!   that appear in both, and checked against TechSpot (5800X3D = 3600 + 70%,
//!   9900K = 9600K + 27%, 7500F = 12400F + 20%, X3D round-up 2026-04-13).
//! - GPUs: Tom's Hardware GPU hierarchy (ultra, 9800X3D, 2026-06-24), older
//!   cards from its 2022-2024 table on the same scale. Two values there that
//!   contradict its own older table (RX 7600 XT at 1080p, RX 6600 and 6650 XT
//!   at 1440p) are replaced by the scaled older ones.
//! - Board power / power supply: NVIDIA, AMD and MSI tables.
//! - Prices: TechSpot 2026-11, used only to order the suggestions, never shown.
//!
//! `est: true` marks values that are scaled or interpolated, not read directly.

use std::sync::OnceLock;

/// Year and month of the data.
pub const DATA_DATE: (u32, u32) = (2026, 12);

#[derive(Debug, PartialEq)]
pub struct Cpu {
    pub name: &'static str,
    /// "AM4", "AM5", "LGA1700"...
    pub socket: &'static str,
    /// Average gaming speed, Ryzen 7 9850X3D = 100.
    pub score: f64,
    pub est: bool,
}

#[derive(Debug, PartialEq)]
pub struct Gpu {
    pub name: &'static str,
    /// GB
    pub vram: u32,
    /// Average speed at 1080p, 1440p and 4K, RTX 5090 = 100 at each.
    pub speed: [f64; 3],
    pub est: bool,
}

const fn c(name: &'static str, socket: &'static str, score: f64) -> Cpu {
    Cpu { name, socket, score, est: false }
}
const fn ce(name: &'static str, socket: &'static str, score: f64) -> Cpu {
    Cpu { name, socket, score, est: true }
}
const fn g(name: &'static str, vram: u32, a: f64, b: f64, c: f64) -> Gpu {
    Gpu { name, vram, speed: [a, b, c], est: false }
}
const fn ge(name: &'static str, vram: u32, a: f64, b: f64, c: f64) -> Gpu {
    Gpu { name, vram, speed: [a, b, c], est: true }
}

pub const CPUS: &[Cpu] = &[
    c("Ryzen 7 9850X3D", "AM5", 100.0),
    c("Ryzen 7 9800X3D", "AM5", 97.0),
    ce("Ryzen 9 9950X3D2", "AM5", 97.0),
    c("Ryzen 9 9950X3D", "AM5", 95.7),
    c("Ryzen 9 9900X3D", "AM5", 86.9),
    c("Ryzen 7 7800X3D", "AM5", 85.6),
    c("Ryzen 9 7950X3D", "AM5", 83.9),
    ce("Ryzen 7 7700X3D", "AM5", 82.0),
    c("Ryzen 5 7600X3D", "AM5", 80.6),
    ce("Ryzen 5 7500X3D", "AM5", 78.0),
    c("Ryzen 9 7900X3D", "AM5", 77.1),
    c("Ryzen 9 9950X", "AM5", 76.9),
    ce("Ryzen 7 9700X", "AM5", 75.7),
    c("Ryzen 9 9900X", "AM5", 73.9),
    c("Ryzen 5 9600X", "AM5", 72.6),
    ce("Ryzen 5 9600", "AM5", 71.0),
    c("Ryzen 9 7950X", "AM5", 71.0),
    c("Ryzen 7 7700X", "AM5", 70.6),
    ce("Ryzen 7 7700", "AM5", 69.9),
    c("Ryzen 9 7900X", "AM5", 69.2),
    ce("Ryzen 9 7900", "AM5", 67.1),
    c("Ryzen 5 7600X", "AM5", 67.3),
    ce("Ryzen 5 7600", "AM5", 64.2),
    ce("Ryzen 5 7500F", "AM5", 62.0),
    ce("Ryzen 5 7400F", "AM5", 59.0),
    ce("Ryzen 7 8700G", "AM5", 55.0),
    ce("Ryzen 7 8700F", "AM5", 55.0),
    ce("Ryzen 5 8600G", "AM5", 52.0),
    ce("Ryzen 5 8400F", "AM5", 51.5),
    ce("Ryzen 7 5800X3D", "AM4", 72.0),
    ce("Ryzen 7 5700X3D", "AM4", 68.0),
    ce("Ryzen 5 5600X3D", "AM4", 65.0),
    ce("Ryzen 5 5500X3D", "AM4", 60.0),
    ce("Ryzen 9 5950X", "AM4", 55.3),
    ce("Ryzen 9 5900X", "AM4", 55.1),
    ce("Ryzen 9 5900XT", "AM4", 55.1),
    ce("Ryzen 7 5800XT", "AM4", 55.0),
    ce("Ryzen 7 5800X", "AM4", 54.5),
    ce("Ryzen 7 5700X", "AM4", 53.4),
    ce("Ryzen 5 5600XT", "AM4", 52.5),
    ce("Ryzen 5 5600X", "AM4", 51.9),
    ce("Ryzen 5 5600", "AM4", 51.0),
    ce("Ryzen 5 5600F", "AM4", 50.0),
    ce("Ryzen 7 5700", "AM4", 46.0),
    ce("Ryzen 7 5700G", "AM4", 45.0),
    ce("Ryzen 5 5600G", "AM4", 43.0),
    ce("Ryzen 5 5600GT", "AM4", 43.0),
    ce("Ryzen 5 5500GT", "AM4", 42.0),
    ce("Ryzen 5 5500", "AM4", 42.0),
    ce("Ryzen 9 3950X", "AM4", 43.0),
    ce("Ryzen 9 3900X", "AM4", 42.5),
    ce("Ryzen 9 3900XT", "AM4", 42.5),
    ce("Ryzen 7 3800XT", "AM4", 42.5),
    ce("Ryzen 7 3800X", "AM4", 42.0),
    ce("Ryzen 7 3700X", "AM4", 42.0),
    ce("Ryzen 5 3600XT", "AM4", 41.5),
    ce("Ryzen 5 3600X", "AM4", 41.0),
    ce("Ryzen 5 3600", "AM4", 41.0),
    ce("Ryzen 3 3300X", "AM4", 39.5),
    ce("Ryzen 5 3500X", "AM4", 39.0),
    ce("Ryzen 5 3500", "AM4", 37.0),
    ce("Ryzen 5 4500", "AM4", 37.0),
    ce("Ryzen 3 3100", "AM4", 34.0),
    ce("Ryzen 3 4100", "AM4", 33.0),
    ce("Ryzen 7 2700X", "AM4", 35.0),
    ce("Ryzen 7 2700", "AM4", 33.0),
    ce("Ryzen 5 2600X", "AM4", 34.0),
    ce("Ryzen 5 2600", "AM4", 33.0),
    ce("Ryzen 7 1800X", "AM4", 32.0),
    ce("Ryzen 7 1700X", "AM4", 31.0),
    ce("Ryzen 7 1700", "AM4", 30.0),
    ce("Ryzen 5 1600X", "AM4", 30.0),
    ce("Ryzen 5 1600", "AM4", 29.0),
    ce("Ryzen 5 1500X", "AM4", 26.0),
    ce("Ryzen 5 1400", "AM4", 24.0),
    ce("Ryzen 3 1300X", "AM4", 24.0),
    ce("Ryzen 3 1200", "AM4", 22.0),
    ce("Ryzen 5 3400G", "AM4", 28.0),
    ce("Ryzen 3 3200G", "AM4", 26.0),
    ce("Ryzen 5 2400G", "AM4", 26.0),
    ce("Ryzen 3 2200G", "AM4", 24.0),
    c("Core Ultra 7 270K Plus", "LGA1851", 77.5),
    c("Core Ultra 5 250K Plus", "LGA1851", 73.3),
    c("Core Ultra 9 285K", "LGA1851", 71.8),
    ce("Core Ultra 9 285", "LGA1851", 69.0),
    c("Core Ultra 7 265K", "LGA1851", 70.3),
    ce("Core Ultra 7 265", "LGA1851", 68.0),
    c("Core Ultra 5 245K", "LGA1851", 67.1),
    ce("Core Ultra 5 245", "LGA1851", 65.0),
    ce("Core Ultra 5 235", "LGA1851", 64.0),
    c("Core Ultra 5 225", "LGA1851", 62.5),
    ce("Core i9-14900KS", "LGA1700", 79.0),
    c("Core i9-14900K", "LGA1700", 78.2),
    ce("Core i9-14900", "LGA1700", 75.0),
    ce("Core i9-13900KS", "LGA1700", 78.0),
    c("Core i9-13900K", "LGA1700", 76.8),
    ce("Core i9-13900", "LGA1700", 74.0),
    c("Core i7-14700K", "LGA1700", 76.4),
    ce("Core i7-14700", "LGA1700", 73.0),
    c("Core i7-13700K", "LGA1700", 75.8),
    ce("Core i7-13700", "LGA1700", 71.0),
    c("Core i5-14600K", "LGA1700", 72.8),
    c("Core i5-13600K", "LGA1700", 70.9),
    ce("Core i5-14500", "LGA1700", 62.0),
    ce("Core i5-13500", "LGA1700", 61.0),
    c("Core i5-14400", "LGA1700", 58.0),
    ce("Core i5-13400", "LGA1700", 57.0),
    ce("Core i9-12900KS", "LGA1700", 69.0),
    ce("Core i9-12900K", "LGA1700", 68.0),
    ce("Core i9-12900", "LGA1700", 66.0),
    c("Core i7-12700K", "LGA1700", 65.8),
    ce("Core i7-12700", "LGA1700", 64.0),
    c("Core i5-12600K", "LGA1700", 60.8),
    ce("Core i5-12600", "LGA1700", 53.5),
    ce("Core i5-12500", "LGA1700", 52.5),
    ce("Core i5-12400", "LGA1700", 51.5),
    ce("Core i3-14100", "LGA1700", 44.0),
    ce("Core i3-13100", "LGA1700", 43.0),
    ce("Core i3-12100", "LGA1700", 42.0),
    ce("Core i9-11900K", "LGA1200", 53.0),
    ce("Core i7-11700K", "LGA1200", 51.0),
    ce("Core i7-11700", "LGA1200", 49.0),
    ce("Core i5-11600K", "LGA1200", 50.0),
    ce("Core i5-11500", "LGA1200", 49.0),
    ce("Core i5-11400", "LGA1200", 47.5),
    ce("Core i9-10900K", "LGA1200", 51.0),
    ce("Core i9-10850K", "LGA1200", 51.0),
    ce("Core i9-10900", "LGA1200", 49.0),
    ce("Core i7-10700K", "LGA1200", 49.5),
    ce("Core i7-10700", "LGA1200", 47.0),
    ce("Core i5-10600K", "LGA1200", 46.0),
    ce("Core i5-10600", "LGA1200", 45.0),
    ce("Core i5-10500", "LGA1200", 44.0),
    ce("Core i5-10400", "LGA1200", 43.0),
    ce("Core i3-10300", "LGA1200", 38.0),
    ce("Core i3-10105", "LGA1200", 37.0),
    ce("Core i3-10100", "LGA1200", 37.0),
    ce("Core i9-9900KS", "LGA1151", 50.0),
    ce("Core i9-9900K", "LGA1151", 49.0),
    ce("Core i9-9900", "LGA1151", 47.0),
    ce("Core i7-9700K", "LGA1151", 45.0),
    ce("Core i7-9700", "LGA1151", 43.0),
    ce("Core i5-9600K", "LGA1151", 39.5),
    ce("Core i5-9600", "LGA1151", 39.0),
    ce("Core i5-9500", "LGA1151", 38.0),
    ce("Core i5-9400", "LGA1151", 38.0),
    ce("Core i3-9100", "LGA1151", 30.0),
    ce("Core i7-8086K", "LGA1151", 43.0),
    ce("Core i7-8700K", "LGA1151", 43.0),
    ce("Core i7-8700", "LGA1151", 41.0),
    ce("Core i5-8600K", "LGA1151", 39.0),
    ce("Core i5-8600", "LGA1151", 38.5),
    ce("Core i5-8500", "LGA1151", 38.0),
    ce("Core i5-8400", "LGA1151", 37.5),
    ce("Core i3-8350K", "LGA1151", 32.0),
    ce("Core i3-8100", "LGA1151", 29.0),
    ce("Core i7-7700K", "LGA1151", 36.0),
    ce("Core i7-7700", "LGA1151", 34.0),
    ce("Core i5-7600K", "LGA1151", 29.0),
    ce("Core i5-7600", "LGA1151", 28.0),
    ce("Core i5-7500", "LGA1151", 27.0),
    ce("Core i5-7400", "LGA1151", 26.0),
    ce("Core i7-6700K", "LGA1151", 34.0),
    ce("Core i7-6700", "LGA1151", 32.0),
    ce("Core i5-6600K", "LGA1151", 28.0),
    ce("Core i5-6600", "LGA1151", 27.0),
    ce("Core i5-6500", "LGA1151", 26.0),
    ce("Core i5-6400", "LGA1151", 24.0),
    ce("Core i7-4790K", "LGA1150", 31.0),
    ce("Core i7-4790", "LGA1150", 29.0),
    ce("Core i7-4770K", "LGA1150", 29.0),
    ce("Core i7-4770", "LGA1150", 28.0),
    ce("Core i5-4690K", "LGA1150", 24.0),
    ce("Core i5-4670K", "LGA1150", 24.0),
    ce("Core i5-4690", "LGA1150", 24.0),
    ce("Core i5-4590", "LGA1150", 23.0),
    ce("Core i5-4570", "LGA1150", 22.0),
    ce("Core i5-4460", "LGA1150", 21.0),
];

pub const GPUS: &[Gpu] = &[
    g("GeForce RTX 5090", 32, 100.0, 100.0, 100.0),
    g("GeForce RTX 5080", 16, 81.9, 76.7, 69.8),
    g("GeForce RTX 5070 Ti", 16, 76.2, 69.8, 61.9),
    g("GeForce RTX 5070", 12, 65.1, 57.6, 49.0),
    g("GeForce RTX 5060 Ti 16GB", 16, 51.6, 43.9, 36.3),
    g("GeForce RTX 5060 Ti 8GB", 8, 49.3, 41.0, 25.4),
    g("GeForce RTX 5060", 8, 43.4, 35.8, 19.6),
    g("GeForce RTX 5050", 8, 34.0, 27.1, 15.4),
    g("GeForce RTX 4090", 24, 90.1, 85.7, 80.4),
    g("GeForce RTX 4080 Super", 16, 78.0, 70.9, 62.6),
    g("GeForce RTX 4080", 16, 77.2, 70.3, 60.9),
    g("GeForce RTX 4070 Ti Super", 16, 69.3, 62.1, 52.8),
    g("GeForce RTX 4070 Ti", 12, 66.3, 58.6, 48.6),
    g("GeForce RTX 4070 Super", 12, 62.2, 54.5, 44.4),
    g("GeForce RTX 4070", 12, 54.7, 46.5, 37.2),
    g("GeForce RTX 4060 Ti 16GB", 16, 43.8, 36.2, 28.2),
    g("GeForce RTX 4060 Ti 8GB", 8, 43.2, 35.2, 21.5),
    g("GeForce RTX 4060", 8, 35.1, 28.4, 15.7),
    g("GeForce RTX 3090 Ti", 24, 64.7, 59.7, 53.5),
    g("GeForce RTX 3090", 24, 60.3, 54.7, 47.9),
    g("GeForce RTX 3080 Ti", 12, 58.7, 53.3, 46.0),
    ge("GeForce RTX 3080 12GB", 12, 57.1, 52.0, 42.7),
    g("GeForce RTX 3080", 10, 54.8, 49.0, 39.6),
    g("GeForce RTX 3070 Ti", 8, 46.4, 40.0, 23.5),
    g("GeForce RTX 3070", 8, 42.8, 34.8, 23.6),
    g("GeForce RTX 3060 Ti", 8, 36.4, 30.5, 17.5),
    g("GeForce RTX 3060", 12, 30.2, 25.0, 20.0),
    ge("GeForce RTX 3060 8GB", 8, 26.0, 21.0, 12.5),
    g("GeForce RTX 3050", 8, 21.9, 17.8, 11.4),
    ge("GeForce RTX 3050 6GB", 6, 17.5, 13.5, 8.0),
    ge("GeForce RTX 2080 Ti", 11, 38.8, 34.2, 25.0),
    ge("GeForce RTX 2080 Super", 8, 34.6, 29.8, 19.3),
    ge("GeForce RTX 2080", 8, 33.2, 28.5, 18.3),
    ge("GeForce RTX 2070 Super", 8, 31.2, 26.4, 17.0),
    ge("GeForce RTX 2070", 8, 28.1, 23.4, 15.0),
    ge("GeForce RTX 2060 Super", 8, 26.4, 21.8, 14.0),
    ge("GeForce RTX 2060", 6, 22.3, 18.2, 10.5),
    ge("GeForce GTX 1660 Super", 6, 18.8, 15.0, 9.0),
    ge("GeForce GTX 1660 Ti", 6, 18.8, 15.0, 9.0),
    ge("GeForce GTX 1660", 6, 17.2, 13.7, 8.0),
    ge("GeForce GTX 1650 Super", 4, 13.6, 9.6, 5.0),
    ge("GeForce GTX 1650", 4, 11.0, 8.0, 4.0),
    ge("GeForce GTX 1630", 4, 6.8, 4.8, 2.5),
    ge("GeForce GTX 1080 Ti", 11, 26.7, 22.7, 15.5),
    ge("GeForce GTX 1080", 8, 21.3, 17.8, 11.0),
    ge("GeForce GTX 1070 Ti", 8, 20.5, 17.2, 10.5),
    ge("GeForce GTX 1070", 8, 18.0, 15.0, 9.0),
    ge("GeForce GTX 1060 6GB", 6, 12.9, 10.4, 6.0),
    ge("GeForce GTX 1060 3GB", 3, 10.5, 7.5, 4.0),
    ge("GeForce GTX 1050 Ti", 4, 8.0, 6.0, 3.0),
    ge("GeForce GTX 1050", 2, 5.5, 3.8, 2.0),
    ge("GeForce GTX 980 Ti", 6, 14.4, 12.0, 7.0),
    ge("GeForce GTX 980", 4, 11.6, 9.0, 5.0),
    ge("GeForce GTX 970", 4, 10.7, 8.2, 4.5),
    ge("GeForce GTX 960", 4, 7.0, 5.0, 2.5),
    g("Radeon RX 9070 XT", 16, 76.9, 69.7, 59.4),
    g("Radeon RX 9070", 16, 69.1, 62.1, 52.1),
    g("Radeon RX 9070 GRE", 12, 59.2, 51.8, 41.8),
    g("Radeon RX 9060 XT 16GB", 16, 48.2, 40.2, 31.7),
    g("Radeon RX 9060 XT 8GB", 8, 45.7, 37.3, 26.8),
    g("Radeon RX 7900 XTX", 24, 79.3, 73.1, 63.7),
    g("Radeon RX 7900 XT", 20, 71.3, 64.6, 54.0),
    ge("Radeon RX 7900 GRE", 16, 61.7, 54.6, 45.3),
    g("Radeon RX 7800 XT", 16, 58.1, 50.7, 40.7),
    g("Radeon RX 7700 XT", 12, 50.5, 43.4, 34.3),
    ge("Radeon RX 7600 XT", 16, 38.0, 30.0, 23.1),
    g("Radeon RX 7600", 8, 34.3, 27.2, 16.6),
    g("Radeon RX 6950 XT", 16, 60.5, 53.5, 43.6),
    g("Radeon RX 6900 XT", 16, 57.4, 50.2, 40.5),
    g("Radeon RX 6800 XT", 16, 54.9, 47.6, 38.1),
    ge("Radeon RX 6800", 16, 50.5, 42.5, 33.2),
    g("Radeon RX 6750 XT", 12, 40.8, 34.4, 26.7),
    g("Radeon RX 6700 XT", 12, 38.9, 32.5, 25.3),
    ge("Radeon RX 6700", 10, 34.7, 28.4, 20.6),
    ge("Radeon RX 6650 XT", 8, 31.5, 25.5, 17.1),
    g("Radeon RX 6600 XT", 8, 30.8, 24.3, 15.6),
    ge("Radeon RX 6600", 8, 25.5, 20.2, 13.1),
    ge("Radeon RX 6500 XT", 4, 11.0, 7.5, 3.5),
    ge("Radeon RX 6400", 4, 9.0, 6.0, 3.0),
    ge("Radeon RX 5700 XT", 8, 29.5, 24.0, 15.4),
    ge("Radeon RX 5700", 8, 26.0, 21.1, 13.5),
    ge("Radeon RX 5600 XT", 6, 23.2, 18.5, 10.5),
    ge("Radeon RX 5500 XT 8GB", 8, 15.9, 12.7, 7.5),
    ge("Radeon RX 5500 XT 4GB", 4, 13.4, 9.5, 5.0),
    ge("Radeon VII", 16, 28.0, 24.0, 19.8),
    ge("Radeon RX Vega 64", 8, 22.8, 18.8, 12.3),
    ge("Radeon RX Vega 56", 8, 20.3, 16.7, 11.0),
    ge("Radeon RX 590", 8, 15.8, 13.1, 8.0),
    ge("Radeon RX 580 8GB", 8, 14.2, 11.7, 7.0),
    ge("Radeon RX 580 4GB", 4, 12.5, 9.5, 5.0),
    ge("Radeon RX 480", 8, 13.4, 11.0, 6.6),
    ge("Radeon RX 570", 4, 11.3, 9.0, 4.8),
    ge("Radeon RX 470", 4, 10.7, 8.5, 4.5),
    ge("Radeon RX 560", 4, 6.0, 4.3, 2.0),
    ge("Radeon RX 550", 4, 4.0, 2.8, 1.4),
    g("Arc B580", 12, 35.1, 30.3, 24.9),
    g("Arc B570", 10, 31.1, 26.5, 17.7),
    ge("Arc A770 16GB", 16, 30.9, 27.1, 22.2),
    ge("Arc A770 8GB", 8, 30.3, 25.9, 17.4),
    ge("Arc A750", 8, 28.5, 24.2, 16.3),
    ge("Arc A580", 8, 26.2, 22.0, 14.6),
    ge("Arc A380", 6, 11.4, 8.8, 5.5),
];

/// Graphics built into a desktop processor. Rough on purpose: any real card is far ahead.
pub const IGPU: Gpu = ge("", 0, 4.0, 2.5, 1.2);

pub fn cpu(name: &str) -> Option<&'static Cpu> {
    CPUS.iter().find(|c| c.name == name)
}

pub fn gpu(name: &str) -> Option<&'static Gpu> {
    GPUS.iter().find(|g| g.name == name)
}

/// Uppercase words of a device name, without (R)/(TM) marks.
fn words(name: &str) -> Vec<String> {
    let n = name.to_uppercase().replace("(R)", " ").replace("(TM)", " ").replace(['®', '™'], " ");
    n.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// The tables' names split into words, once.
fn cpu_words() -> &'static [Vec<String>] {
    static W: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    W.get_or_init(|| CPUS.iter().map(|c| words(c.name)).collect())
}

/// "16GB" -> 16
fn mem(s: &str) -> Option<f64> {
    s.strip_suffix("GB").and_then(|n| n.parse().ok())
}

fn gpu_words() -> &'static [Vec<String>] {
    static W: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    W.get_or_init(|| {
        let model = |g: &Gpu| words(g.name).into_iter().filter(|x| mem(x).is_none() && x != "GEFORCE" && x != "RADEON").collect();
        GPUS.iter().map(model).collect()
    })
}

/// Find the desktop processor Windows names, e.g. "AMD Ryzen 5 5600X 6-Core
/// Processor". The model must match exactly: "5600H" or "7840HS" (laptops) and
/// "PRO" or Threadripper parts find nothing rather than a similar chip.
pub fn find_cpu(name: &str) -> Option<&'static Cpu> {
    let w = words(name);
    if w.iter().any(|x| x == "PRO" || x == "THREADRIPPER" || x == "XEON") {
        return None;
    }
    let exact = |family: &[&str], model: &str| {
        let i = cpu_words().iter().position(|cw| family.iter().all(|f| cw.iter().any(|x| x == f)) && cw.iter().any(|x| x == model))?;
        Some(&CPUS[i])
    };
    let i = w.iter().position(|x| x == "RYZEN" || x == "CORE")?;
    let ultra = w.get(i + 1).is_some_and(|x| x == "ULTRA");
    let (family, model): (Vec<&str>, &String) = if ultra {
        (vec!["CORE", "ULTRA", w.get(i + 2)?], w.get(i + 3)?)
    } else {
        (vec![&w[i], w.get(i + 1)?], w.get(i + 2)?)
    };
    exact(&family, model).or_else(|| {
        // Intel "F" (no built-in graphics) is the same chip: 14600KF = 14600K.
        let base = model.strip_suffix('F').filter(|_| w[i] == "CORE")?;
        exact(&family, base)
    })
}

/// Find a desktop card by its Windows name. `vram_gb` tells apart cards sold
/// with two memory sizes. Laptop chips and unknown models find nothing.
pub fn find_gpu(name: &str, vram_gb: Option<f64>) -> Option<&'static Gpu> {
    let w = words(name);
    if w.iter().any(|x| x == "LAPTOP" || x == "MOBILE" || x == "MAX" || x == "QUADRO") {
        return None;
    }
    let i = w.iter().position(|x| ["RTX", "GTX", "RX", "ARC", "VII"].contains(&x.as_str()))?;
    let mut key: Vec<&str> = vec![&w[i]];
    for x in &w[i + 1..] {
        // "50TH ANNIVERSARY", "SERIES", "GRAPHICS", "8GB" end the model name.
        let number = x.len() >= 3 && x.chars().any(|c| c.is_ascii_digit()) && !x.ends_with("GB");
        let first = key.len() == 1 || (key.len() == 2 && key[1] == "VEGA");
        match x.as_str() {
            "VEGA" | "TI" | "SUPER" | "XT" | "XTX" | "GRE" => key.push(x),
            "56" | "64" if key.last() == Some(&"VEGA") => key.push(x),
            _ if first && number => key.push(x),
            // A second number or a letter variant ("4090 D", "580 2048SP") is another card.
            "D" | "2048SP" | "M" => return None,
            _ => break,
        }
    }
    // The size in the name wins over the one Windows reports.
    let want = w.iter().find_map(|x| mem(x)).or(vram_gb);
    let same: Vec<&Gpu> = GPUS.iter().zip(gpu_words()).filter(|(_, gw)| **gw == key).map(|(g, _)| g).collect();
    match (same.len(), want) {
        (0, _) => None,
        (1, _) => Some(same[0]),
        (_, Some(v)) => same.into_iter().min_by(|a, b| (a.vram as f64 - v).abs().total_cmp(&(b.vram as f64 - v).abs())),
        // Two sizes and no reading: the smaller one, so memory is never overstated.
        (_, None) => same.into_iter().min_by_key(|g| g.vram),
    }
}

/* ---------- What is worth buying ---------- */

pub struct BuyGpu {
    pub name: &'static str,
    /// Lowest price in USD in late 2026; orders the suggestions only.
    pub price: f64,
    /// Power supply its maker recommends, W.
    pub psu: u32,
}

/// Cards new in shops that TechSpot does not call "do not buy" (2026-11-29).
/// Left out for that reason: RTX 5050, 5060, 5080, 5090. The RTX 5060 Ti 16GB and
/// 5070 Ti are poor value too, but the owner wants NVIDIA in every price class
/// (2026-12-30), so they are shown with a plain note on price. Arc B570/B580
/// are left out too: nearly sold out, and slow without Resizable BAR.
pub const BUY_GPUS: &[BuyGpu] = &[
    BuyGpu { name: "GeForce RTX 5060 Ti 8GB", price: 500.0, psu: 600 },
    BuyGpu { name: "Radeon RX 9060 XT 8GB", price: 520.0, psu: 550 },
    BuyGpu { name: "Radeon RX 9060 XT 16GB", price: 620.0, psu: 550 },
    BuyGpu { name: "GeForce RTX 5060 Ti 16GB", price: 810.0, psu: 600 },
    BuyGpu { name: "Radeon RX 9070 GRE", price: 730.0, psu: 650 },
    BuyGpu { name: "GeForce RTX 5070", price: 900.0, psu: 650 },
    BuyGpu { name: "Radeon RX 9070", price: 935.0, psu: 650 },
    BuyGpu { name: "Radeon RX 9070 XT", price: 980.0, psu: 750 },
    BuyGpu { name: "GeForce RTX 5070 Ti", price: 1440.0, psu: 750 },
];

/// Processors to suggest, cheapest first within a socket, with a price in USD.
pub const BUY_CPUS: &[(&str, f64)] = &[
    ("Ryzen 5 5600", 135.0),
    ("Ryzen 7 5700X", 170.0),
    ("Ryzen 7 5800X3D", 340.0),
    ("Ryzen 5 7600X", 164.0),
    ("Ryzen 5 7500X3D", 230.0),
    ("Ryzen 7 9800X3D", 400.0),
    ("Core i5-14600K", 230.0),
    ("Core i7-14700K", 360.0),
    ("Core Ultra 5 250K Plus", 220.0),
    ("Core Ultra 7 270K Plus", 320.0),
];

pub struct Combo {
    pub cpu: &'static str,
    pub gpu: &'static str,
    /// 0 = 1080p, 1 = 1440p, 2 = 4K.
    pub res: usize,
    pub fast: bool,
}

/// Pairs that fit each other: for every goal one AMD and one Intel + NVIDIA.
/// Based on the December 2026 builds of Telepolis and Fanboy.pl. A test checks
/// that the model agrees with every one of them.
pub const COMBOS: &[Combo] = &[
    Combo { cpu: "Ryzen 5 5600", gpu: "Radeon RX 9060 XT 16GB", res: 0, fast: false },
    Combo { cpu: "Core i5-14600K", gpu: "GeForce RTX 5060 Ti 16GB", res: 0, fast: false },
    Combo { cpu: "Ryzen 5 7500X3D", gpu: "Radeon RX 9070 GRE", res: 0, fast: true },
    Combo { cpu: "Core Ultra 5 250K Plus", gpu: "GeForce RTX 5070", res: 0, fast: true },
    Combo { cpu: "Ryzen 5 7600X", gpu: "Radeon RX 9070 GRE", res: 1, fast: false },
    Combo { cpu: "Core Ultra 5 250K Plus", gpu: "GeForce RTX 5070", res: 1, fast: false },
    Combo { cpu: "Ryzen 7 9800X3D", gpu: "Radeon RX 9070 XT", res: 1, fast: true },
    Combo { cpu: "Core Ultra 7 270K Plus", gpu: "GeForce RTX 5070", res: 1, fast: true },
    Combo { cpu: "Ryzen 5 7500X3D", gpu: "Radeon RX 9070 XT", res: 2, fast: false },
    Combo { cpu: "Core Ultra 7 270K Plus", gpu: "GeForce RTX 5070 Ti", res: 2, fast: false },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sane() {
        for (i, c) in CPUS.iter().enumerate() {
            assert!(c.score > 15.0 && c.score <= 100.0, "{}", c.name);
            assert!(CPUS[i + 1..].iter().all(|o| o.name != c.name), "twice: {}", c.name);
            assert_eq!(find_cpu(c.name), Some(c), "finds itself");
        }
        for (i, g) in GPUS.iter().enumerate() {
            let [a, b, c] = g.speed;
            assert!(a <= 100.0 && a >= b && b >= c && c > 0.0, "{}: slower at higher resolution", g.name);
            assert!(GPUS[i + 1..].iter().all(|o| o.name != g.name), "twice: {}", g.name);
            assert_eq!(find_gpu(g.name, Some(g.vram as f64)), Some(g), "finds itself");
        }
        for b in BUY_GPUS {
            assert!(gpu(b.name).is_some(), "{}", b.name);
        }
        assert!(BUY_CPUS.iter().all(|(n, _)| cpu(n).is_some()));
    }

    #[test]
    fn newer_is_not_slower_in_the_same_line() {
        for (slow, fast) in [
            ("GeForce RTX 3060", "GeForce RTX 4060"), ("GeForce RTX 4060", "GeForce RTX 5060"), ("GeForce RTX 2060", "GeForce RTX 3060"),
            ("GeForce GTX 1060 6GB", "GeForce GTX 1660"), ("Radeon RX 580 8GB", "Radeon RX 6600"), ("Radeon RX 6600", "Radeon RX 7600"),
            ("Radeon RX 7600", "Radeon RX 7600 XT"), ("Radeon RX 7600 XT", "Radeon RX 9060 XT 16GB"), ("Radeon RX 6600", "Radeon RX 6650 XT"),
        ] {
            for r in 0..2 {
                assert!(gpu(slow).unwrap().speed[r] < gpu(fast).unwrap().speed[r], "{slow} < {fast} at {r}");
            }
        }
        for (slow, fast) in [("Ryzen 5 1600", "Ryzen 5 2600"), ("Ryzen 5 2600", "Ryzen 5 3600"), ("Ryzen 5 3600", "Ryzen 5 5600"), ("Ryzen 5 5600", "Ryzen 5 7600"), ("Ryzen 7 5700", "Ryzen 7 5700X"), ("Core i5-10400", "Core i5-11400"), ("Core i5-11400", "Core i5-12400"), ("Core i5-12400", "Core i5-13400")] {
            assert!(cpu(slow).unwrap().score < cpu(fast).unwrap().score, "{slow} < {fast}");
        }
    }

    #[test]
    fn reads_windows_cpu_names() {
        for (win, want) in [
            ("AMD Ryzen 5 5600X 6-Core Processor", "Ryzen 5 5600X"),
            ("AMD Ryzen 5 5600 6-Core Processor", "Ryzen 5 5600"),
            ("AMD Ryzen 7 5700X3D 8-Core Processor", "Ryzen 7 5700X3D"),
            ("AMD Ryzen 5 3400G with Radeon Vega Graphics", "Ryzen 5 3400G"),
            ("AMD Ryzen 9 9950X3D 16-Core Processor", "Ryzen 9 9950X3D"),
            ("12th Gen Intel(R) Core(TM) i5-12400F", "Core i5-12400"),
            ("Intel(R) Core(TM) i5-14600KF", "Core i5-14600K"),
            ("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", "Core i7-8700K"),
            ("Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz", "Core i5-9400"),
            ("Intel(R) Core(TM) i9-9900KS CPU @ 4.00GHz", "Core i9-9900KS"),
            ("Intel(R) Core(TM) Ultra 7 265KF", "Core Ultra 7 265K"),
            ("Intel(R) Core(TM) Ultra 5 225F", "Core Ultra 5 225"),
            ("Intel(R) Core(TM) Ultra 7 270K Plus", "Core Ultra 7 270K Plus"),
        ] {
            assert_eq!(find_cpu(win).map(|c| c.name), Some(want), "{win}");
        }
        for no in [
            "AMD Ryzen 5 5600H with Radeon Graphics", "AMD Ryzen 7 7840HS w/ Radeon 780M Graphics", "AMD Ryzen AI 9 HX 370 w/ Radeon 890M",
            "13th Gen Intel(R) Core(TM) i7-13700H", "Intel(R) Core(TM) i9-14900HX", "11th Gen Intel(R) Core(TM) i7-1185G7 @ 3.00GHz",
            "Intel(R) Core(TM) i7-14700T", "Intel(R) Core(TM) Ultra 7 155H", "Intel(R) Xeon(R) CPU E5-2670", "AMD Ryzen Threadripper 3960X 24-Core Processor",
            "AMD Ryzen 5 PRO 5650G with Radeon Graphics", "AMD Ryzen 7 5600X", "Intel(R) Core(TM) 7 240H", "AMD Ryzen", "Core", "",
        ] {
            assert_eq!(find_cpu(no).map(|c| c.name), None, "{no}");
        }
    }

    #[test]
    fn reads_windows_gpu_names() {
        for (win, vram, want) in [
            ("NVIDIA GeForce RTX 4070", None, "GeForce RTX 4070"),
            ("NVIDIA GeForce RTX 4070 SUPER", None, "GeForce RTX 4070 Super"),
            ("NVIDIA GeForce RTX 4070 Ti SUPER", None, "GeForce RTX 4070 Ti Super"),
            ("NVIDIA GeForce RTX 5060 Ti", Some(15.9), "GeForce RTX 5060 Ti 16GB"),
            ("NVIDIA GeForce RTX 5060 Ti", Some(8.0), "GeForce RTX 5060 Ti 8GB"),
            ("NVIDIA GeForce RTX 5060 Ti", None, "GeForce RTX 5060 Ti 8GB"),
            ("NVIDIA GeForce RTX 3060", Some(12.0), "GeForce RTX 3060"),
            ("NVIDIA GeForce RTX 3080", Some(10.0), "GeForce RTX 3080"),
            ("NVIDIA GeForce GTX 1060 6GB", Some(6.0), "GeForce GTX 1060 6GB"),
            ("NVIDIA GeForce GTX 1060 3GB", None, "GeForce GTX 1060 3GB"),
            ("AMD Radeon RX 6700 XT", None, "Radeon RX 6700 XT"),
            ("AMD Radeon(TM) RX 6600", None, "Radeon RX 6600"),
            ("Radeon RX 580 Series", Some(8.0), "Radeon RX 580 8GB"),
            ("Radeon RX 570 Series", None, "Radeon RX 570"),
            ("AMD Radeon RX 5700 XT 50th Anniversary", None, "Radeon RX 5700 XT"),
            ("Radeon RX Vega", None, ""),
            ("Radeon RX Vega 56", None, "Radeon RX Vega 56"),
            ("AMD Radeon VII", None, "Radeon VII"),
            ("AMD Radeon RX 9070 GRE", None, "Radeon RX 9070 GRE"),
            ("AMD Radeon RX 9060 XT", Some(16.0), "Radeon RX 9060 XT 16GB"),
            ("Intel(R) Arc(TM) B580 Graphics", None, "Arc B580"),
            ("Intel(R) Arc(TM) A770 Graphics", Some(15.9), "Arc A770 16GB"),
        ] {
            assert_eq!(find_gpu(win, vram).map_or("", |c| c.name), want, "{win}");
        }
        for no in [
            "NVIDIA GeForce RTX 4070 Laptop GPU", "NVIDIA GeForce RTX 2060 with Max-Q Design", "AMD Radeon RX 6600M", "AMD Radeon RX 7600M XT", "NVIDIA GeForce RTX 4090 D",
            "Quadro RTX 5000", "NVIDIA RTX A2000", "AMD Radeon(TM) Graphics", "AMD Radeon 780M Graphics", "Intel(R) Arc(TM) Graphics", "Intel(R) Arc(TM) A770M Graphics",
            "Intel(R) UHD Graphics 770", "NVIDIA GeForce RTX 9999", "NVIDIA GeForce MX450", "",
        ] {
            assert_eq!(find_gpu(no, Some(8.0)).map(|c| c.name), None, "{no}");
        }
    }
}
