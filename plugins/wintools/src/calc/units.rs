//! The unit converter's tables.
use winrust_common::t;

/// (category, units as (name, size in the base unit)). Temperature is handled apart.
pub(super) type Units = &'static [(&'static str, f64)];
pub(super) fn categories() -> [(&'static str, Units); 6] {
    [
        (t!("Длина", "Length", tw: "長度", uk: "Довжина", es: "Longitud"), &[("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("km", 1000.0), ("in", 0.0254), ("ft", 0.3048), ("yd", 0.9144), ("mi", 1609.344)]),
        (t!("Масса", "Mass", tw: "質量", uk: "Маса", es: "Masa"), &[("g", 0.001), ("kg", 1.0), ("t", 1000.0), ("oz", 0.028349523125), ("lb", 0.45359237)]),
        (t!("Данные", "Data", tw: "資料", uk: "Дані", es: "Datos"), &[("bit", 0.125), ("B", 1.0), ("KB", 1024.0), ("MB", 1048576.0), ("GB", 1073741824.0), ("TB", 1099511627776.0)]),
        (t!("Скорость", "Speed", tw: "速度", uk: "Швидкість", es: "Velocidad"), &[("m/s", 1.0), ("km/h", 1.0 / 3.6), ("mph", 0.44704), ("knot", 0.514444)]),
        (t!("Площадь", "Area", tw: "面積", uk: "Площа", es: "Área"), &[("cm²", 0.0001), ("m²", 1.0), ("ha", 10000.0), ("km²", 1e6), ("ft²", 0.09290304), ("acre", 4046.8564224)]),
        (t!("Температура", "Temperature", tw: "溫度", uk: "Температура", es: "Temperatura"), &[("°C", 0.0), ("°F", 1.0), ("K", 2.0)]),
    ]
}

pub fn convert(category: usize, v: f64, from: usize, to: usize) -> f64 {
    let units = categories()[category].1;
    if category == 5 {
        let c = match from {
            0 => v,
            1 => (v - 32.0) / 1.8,
            _ => v - 273.15,
        };
        return match to {
            0 => c,
            1 => c * 1.8 + 32.0,
            _ => c + 273.15,
        };
    }
    v * units[from].1 / units[to].1
}
