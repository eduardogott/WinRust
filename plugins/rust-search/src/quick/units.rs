//! Unit conversion typed into the search card: `10 km in miles`, `72 f to c`, `5 ft 10 in in cm`, `3 l em ml`. Only a text that
//! is wholly a conversion is one: a number and a unit (or several of a kind, as feet and inches), a word like "in", a unit.
//! No currencies: their rates would need the network.
use Kind::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Length, Mass, Temperature, Volume, Area, Speed, Time, Data, Rate, Pressure, Energy, Power, Angle }

/// `factor`: how many base units (m, kg, K, l, m², m/s, s, byte, byte/s, Pa, J, W, degree) one of it is.
struct Unit {
    kind: Kind,
    factor: f64,
    sign: &'static str,
    names: &'static str, // lowercase, `|` between them; the sign counts as a name too
}

const fn u(kind: Kind, factor: f64, sign: &'static str, names: &'static str) -> Unit {
    Unit { kind, factor, sign, names }
}

const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const GAL: f64 = 3.785_411_784; // US; the imperial one is "uk gal"
const PI: f64 = std::f64::consts::PI;
const K: f64 = 1024.0;

const UNITS: &[Unit] = &[
    u(Length, 1.0, "m", "meter|meters|metre|metres|metro|metros|mètre|mètres|метр|метра|метров|метрах|метри|метрів"),
    u(Length, 1e3, "km", "kms|kilometer|kilometers|kilometre|kilometres|quilômetro|quilômetros|quilometro|quilometros|kilómetro|kilómetros|kilometro|kilometros|kilomètre|kilomètres|км|километр|километра|километров|километрах|кілометр|кілометри|кілометрів|кілометрах"),
    u(Length, 1e-2, "cm", "centimeter|centimeters|centimetre|centimetres|centímetro|centímetros|centimetro|centimetros|zentimeter|centimètre|centimètres|см|сантиметр|сантиметра|сантиметров|сантиметрах|сантиметрів"),
    u(Length, 1e-3, "mm", "millimeter|millimeters|millimetre|millimetres|milímetro|milímetros|milimetro|milimetros|millimètre|millimètres|мм|миллиметр|миллиметра|миллиметров|миллиметрах|міліметр|міліметрів"),
    u(Length, 1e-6, "µm", "μm|um|micron|microns|micrometer|micrometers|micrômetro|micrômetros|мкм|микрон|микрона|микронов"),
    u(Length, 1e-9, "nm", "nanometer|nanometers|nanometre|nanometres|nanômetro|nanômetros|нм|нанометр|нанометров"),
    u(Length, 1609.344, "mi", "mile|miles|milha|milhas|milla|millas|meile|meilen|mille|milles|миля|мили|миль|милях|милі"),
    u(Length, 0.9144, "yd", "yds|yard|yards|jarda|jardas|yarda|yardas|ярд|ярда|ярдов|ярдах|ярдів"),
    u(Length, FT, "ft", "foot|feet|'|pé|pés|pe|pes|pie|pies|fuß|fuss|pied|pieds|фут|фута|футов|футах|фути|футів"),
    u(Length, 0.0254, "in", "inch|inches|\"|polegada|polegadas|pol|pulgada|pulgadas|zoll|pouce|pouces|дюйм|дюйма|дюймов|дюймах|дюйми|дюймів"),
    u(Length, 1852.0, "nmi", "nautical mile|nautical miles|milha náutica|milhas náuticas|milla náutica|millas náuticas|seemeile|seemeilen|морская миля|морских миль|морских милях"),
    u(Length, 9.460_730_472_580_8e15, "ly", "light year|light years|light-year|light-years|ano-luz|anos-luz|año luz|años luz|lichtjahr|lichtjahre|световой год|световых лет"),
    u(Length, 149_597_870_700.0, "au", "а.е."),

    u(Mass, 1.0, "kg", "kgs|kilo|kilos|kilogram|kilograms|quilo|quilos|quilograma|quilogramas|kilogramo|kilogramos|kilogramm|kilogramme|kilogrammes|кг|килограмм|килограмма|килограммов|килограммах|кілограм|кілограмів|кілограмах"),
    u(Mass, 1e-3, "g", "gr|gram|grams|gramme|grammes|grama|gramas|gramo|gramos|gramm|г|гр|грамм|грамма|граммов|граммах|грам|грамів|грамах"),
    u(Mass, 1e-6, "mg", "milligram|milligrams|miligrama|miligramas|miligramo|miligramos|milligramm|milligramme|milligrammes|мг|миллиграмм|миллиграммов|миллиграммах|міліграм|міліграмів"),
    u(Mass, 1e-9, "µg", "μg|ug|mcg|microgram|micrograms|micrograma|microgramas|microgramo|microgramos|мкг|микрограмм|микрограммов"),
    u(Mass, 1e3, "t", "tonne|tonnes|ton|tons|tonelada|toneladas|metric ton|metric tons|т|тонна|тонны|тонн|тоннах|тонни"),
    u(Mass, LB, "lb", "lbs|pound|pounds|libra|libras|pfund|livre|livres|фунт|фунта|фунтов|фунтах|фунти|фунтів"),
    u(Mass, LB / 16.0, "oz", "ounce|ounces|onça|onças|onza|onzas|unze|unzen|once|onces|унция|унции|унций|унциях|унція|унцій"),
    u(Mass, LB * 14.0, "st", "stone|stones|стоун|стоуна|стоунов"),
    u(Mass, LB * 2000.0, "short ton", "short tons|us ton|us tons"),
    u(Mass, LB * 2240.0, "long ton", "long tons|uk ton|uk tons"),
    u(Mass, 2e-4, "ct", "carat|carats|quilate|quilates|karat|карат|карата|каратов"),

    u(Temperature, 1.0, "°C", "c|º c|° c|ºc|celsius|degrees celsius|degree celsius|graus celsius|grados celsius|grad celsius|degrés celsius|с|°с|цельсий|цельсия|цельсию|градусов цельсия|градусах цельсия"),
    u(Temperature, 5.0 / 9.0, "°F", "f|º f|° f|ºf|fahrenheit|degrees fahrenheit|degree fahrenheit|graus fahrenheit|grados fahrenheit|grad fahrenheit|degrés fahrenheit|фаренгейт|фаренгейта|фаренгейту|градусов фаренгейта|градусах фаренгейта"),
    u(Temperature, 1.0, "K", "kelvin|kelvins|кельвин|кельвина|кельвинов|кельвинах"),

    u(Volume, 1.0, "l", "liter|liters|litre|litres|litro|litros|л|литр|литра|литров|литрах|літр|літра|літрів|літрах"),
    u(Volume, 1e-3, "ml", "milliliter|milliliters|millilitre|millilitres|mililitro|mililitros|cc|мл|миллилитр|миллилитра|миллилитров|миллилитрах|мілілітр|мілілітрів"),
    u(Volume, 1e-2, "cl", "centiliter|centiliters|centilitre|centilitres|centilitro|centilitros|сл"),
    u(Volume, 0.1, "dl", "deciliter|deciliters|decilitre|decilitres|decilitro|decilitros|дл"),
    u(Volume, 1e3, "m³", "m3|m^3|cubic meter|cubic meters|cubic metre|cubic metres|metro cúbico|metros cúbicos|kubikmeter|mètre cube|mètres cubes|м3|м³|м^3|кубометр|кубометра|кубометров|кубометрах"),
    u(Volume, 1e-3, "cm³", "cm3|cm^3|cubic centimeter|cubic centimeters|centímetro cúbico|centímetros cúbicos|kubikzentimeter|см3|см³"),
    u(Volume, 28.316_846_592, "ft³", "ft3|ft^3|cu ft|cubic foot|cubic feet|pé cúbico|pés cúbicos|pie cúbico|pies cúbicos"),
    u(Volume, 0.016_387_064, "in³", "in3|in^3|cu in|cubic inch|cubic inches|polegada cúbica|polegadas cúbicas|pulgada cúbica|pulgadas cúbicas"),
    u(Volume, GAL, "gal", "gallon|gallons|us gal|us gallon|us gallons|galão|galões|galón|galones|gallone|gallonen|галлон|галлона|галлонов|галлонах|галон|галонів"),
    u(Volume, 4.546_09, "uk gal", "uk gallon|uk gallons|imperial gallon|imperial gallons|imp gal"),
    u(Volume, GAL / 4.0, "qt", "quart|quarts|quarto|quartos|cuarto|cuartos|кварта|кварты|кварт"),
    u(Volume, GAL / 8.0, "pt", "pint|pints|pinta|pintas|пинта|пинты|пинт|пинтах"),
    u(Volume, 0.568_261_25, "uk pt", "uk pint|uk pints|imperial pint|imperial pints"),
    u(Volume, GAL / 16.0, "cup", "cups|xícara|xícaras|xicara|xicaras|taza|tazas|tasse|tassen|tasses"),
    u(Volume, GAL / 128.0, "fl oz", "floz|oz|fluid ounce|fluid ounces|onça fluida|onças fluidas|onza líquida|onzas líquidas"),
    u(Volume, GAL / 256.0, "tbsp", "tablespoon|tablespoons|colher de sopa|colheres de sopa|cucharada|cucharadas|esslöffel|el"),
    u(Volume, GAL / 768.0, "tsp", "teaspoon|teaspoons|colher de chá|colheres de chá|cucharadita|cucharaditas|teelöffel|tl"),
    u(Volume, GAL * 42.0, "bbl", "barrel|barrels|barril|barris|barriles|баррель|барреля|баррелей|баррелях"),

    u(Area, 1.0, "m²", "m2|m^2|sqm|sq m|square meter|square meters|square metre|square metres|metro quadrado|metros quadrados|metro cuadrado|metros cuadrados|quadratmeter|qm|mètre carré|mètres carrés|м2|м²|м^2|кв м|кв. м|квадратный метр|квадратных метров|квадратных метрах"),
    u(Area, 1e6, "km²", "km2|km^2|sq km|square kilometer|square kilometers|quilômetro quadrado|quilômetros quadrados|kilómetro cuadrado|kilómetros cuadrados|quadratkilometer|км2|км²|кв км|кв. км"),
    u(Area, 1e-4, "cm²", "cm2|cm^2|sq cm|square centimeter|square centimeters|centímetro quadrado|centímetros quadrados|quadratzentimeter|см2|см²|кв см"),
    u(Area, 1e-6, "mm²", "mm2|mm^2|sq mm|square millimeter|square millimeters|мм2|мм²"),
    u(Area, 1e4, "ha", "hectare|hectares|hectárea|hectáreas|hektar|га|гектар|гектара|гектаров|гектарах|гектарів"),
    u(Area, 4_046.856_422_4, "acre", "ac|acres|acker|акр|акра|акров|акрах|акрів"),
    u(Area, FT * FT, "ft²", "ft2|ft^2|sq ft|sqft|square foot|square feet|pé quadrado|pés quadrados|pie cuadrado|pies cuadrados|кв фут|кв футов"),
    u(Area, 0.0254 * 0.0254, "in²", "in2|in^2|sq in|square inch|square inches|polegada quadrada|polegadas quadradas"),
    u(Area, 0.9144 * 0.9144, "yd²", "yd2|yd^2|sq yd|square yard|square yards|jarda quadrada|jardas quadradas"),
    u(Area, 1609.344 * 1609.344, "mi²", "mi2|mi^2|sq mi|square mile|square miles|milha quadrada|milhas quadradas"),

    u(Speed, 1.0, "m/s", "mps|м/с"),
    u(Speed, 1.0 / 3.6, "km/h", "kmh|kph|kmph|км/ч|км/год"),
    u(Speed, 0.447_04, "mph", "mi/h|миль/ч"),
    u(Speed, 1852.0 / 3600.0, "kn", "kt|kts|knot|knots|nó|nós|nudo|nudos|knoten|nœud|nœuds|узел|узла|узлов|узлах"),
    u(Speed, FT, "ft/s", "fps"),

    u(Time, 1.0, "s", "sec|secs|second|seconds|segundo|segundos|sekunde|sekunden|seconde|secondes|с|сек|секунда|секунды|секунд|секундах"),
    u(Time, 1e-3, "ms", "millisecond|milliseconds|milissegundo|milissegundos|milisegundo|milisegundos|millisekunde|millisekunden|мс|миллисекунда|миллисекунд|миллисекундах"),
    u(Time, 60.0, "min", "m|mins|minute|minutes|minuto|minutos|minuten|мин|минута|минуты|минут|минутах|хв|хвилин|хвилина|хвилини"),
    u(Time, 3600.0, "h", "hr|hrs|hour|hours|hora|horas|stunde|stunden|heure|heures|ч|час|часа|часов|часах|год|година|годин|години"),
    u(Time, 86_400.0, "d", "day|days|dia|dias|día|días|tag|tage|tagen|jour|jours|день|дня|дней|днях|днів|дні"),
    u(Time, 604_800.0, "wk", "week|weeks|semana|semanas|woche|wochen|semaine|semaines|неделя|недели|недель|неделях|тиждень|тижні|тижнів"),
    u(Time, 2_629_746.0, "mo", "month|months|mês|meses|mes|monat|monate|monaten|mois|месяц|месяца|месяцев|месяцах|місяць|місяці|місяців"),
    u(Time, 31_556_952.0, "yr", "y|year|years|ano|anos|año|años|jahr|jahre|jahren|an|ans|année|années|года|лет|годах|рік|роки|років"),

    u(Data, 1.0, "B", "byte|bytes|octet|octets|б|байт|байта|байтах|байтів"),
    u(Data, 0.125, "bit", "bits|бит|бита|битах|біт"),
    u(Data, 125.0, "kbit", "kbits|kilobit|kilobits|кбит"),
    u(Data, 125e3, "Mbit", "mbits|megabit|megabits|мбит"),
    u(Data, 125e6, "Gbit", "gbits|gigabit|gigabits|гбит"),
    u(Data, 1e3, "KB", "kilobyte|kilobytes|кб|килобайт|килобайта|килобайтах|кілобайт"),
    u(Data, 1e6, "MB", "megabyte|megabytes|мб|мегабайт|мегабайта|мегабайтах"),
    u(Data, 1e9, "GB", "gigabyte|gigabytes|гб|гигабайт|гигабайта|гигабайтах|гігабайт"),
    u(Data, 1e12, "TB", "terabyte|terabytes|тб|терабайт|терабайта|терабайтах"),
    u(Data, 1e15, "PB", "petabyte|petabytes|пб|петабайт"),
    u(Data, K, "KiB", "kibibyte|kibibytes|киб"),
    u(Data, K * K, "MiB", "mebibyte|mebibytes|миб"),
    u(Data, K * K * K, "GiB", "gibibyte|gibibytes|гиб"),
    u(Data, K * K * K * K, "TiB", "tebibyte|tebibytes|тиб"),

    u(Rate, 0.125, "bit/s", "bps|бит/с"),
    u(Rate, 125.0, "kbit/s", "kbps|кбит/с"),
    u(Rate, 125e3, "Mbit/s", "mbps|мбит/с"),
    u(Rate, 125e6, "Gbit/s", "gbps|гбит/с"),
    u(Rate, 1.0, "B/s", "б/с"),
    u(Rate, 1e3, "KB/s", "кб/с"),
    u(Rate, 1e6, "MB/s", "мб/с"),
    u(Rate, 1e9, "GB/s", "гб/с"),
    u(Rate, K, "KiB/s", ""),
    u(Rate, K * K, "MiB/s", ""),
    u(Rate, K * K * K, "GiB/s", ""),

    u(Pressure, 1.0, "Pa", "pascal|pascals|pascais|па|паскаль|паскалей"),
    u(Pressure, 1e2, "hPa", "hectopascal|hectopascals|гпа"),
    u(Pressure, 1e3, "kPa", "kilopascal|kilopascals|кпа"),
    u(Pressure, 1e6, "MPa", "megapascal|megapascals|мпа"),
    u(Pressure, 1e5, "bar", "bars|бар|бара|баров|барах"),
    u(Pressure, 1e2, "mbar", "millibar|millibars|мбар"),
    u(Pressure, 101_325.0, "atm", "atmosphere|atmospheres|atmosfera|atmosferas|атм|атмосфера|атмосферы|атмосфер|атмосферах"),
    u(Pressure, 6_894.757_293_168, "psi", ""),
    u(Pressure, 133.322_387_415, "mmHg", "torr|мм рт ст|мм рт. ст."),

    u(Energy, 1.0, "J", "joule|joules|julio|julios|дж|джоуль|джоуля|джоулей|джоулях"),
    u(Energy, 1e3, "kJ", "kilojoule|kilojoules|кдж|килоджоуль|килоджоулей|килоджоулях"),
    u(Energy, 1e6, "MJ", "megajoule|megajoules|мдж"),
    u(Energy, 4.184, "cal", "calorie|calories|caloria|calorias|caloría|calorías|kalorie|kalorien|кал|калория|калории|калорий|калориях"),
    u(Energy, 4184.0, "kcal", "kilocalorie|kilocalories|quilocaloria|quilocalorias|kilocaloría|kilocalorías|kilokalorie|kilokalorien|ккал|килокалория|килокалорий|килокалориях"),
    u(Energy, 3600.0, "Wh", "watt hour|watt hours|вт·ч|втч"),
    u(Energy, 3.6e6, "kWh", "kw/h|kilowatt hour|kilowatt hours|квт·ч|квтч|квт ч"),
    u(Energy, 1_055.055_852_62, "BTU", "btus|бте"),
    u(Energy, 1.602_176_634e-19, "eV", "electronvolt|electronvolts|эв"),

    u(Power, 1.0, "W", "watt|watts|vatio|vatios|вт|ватт|ватта|ваттах|ват"),
    u(Power, 1e3, "kW", "kilowatt|kilowatts|quilowatt|quilowatts|kilovatio|kilovatios|квт|киловатт|киловатта|киловаттах|кіловат"),
    u(Power, 1e6, "MW", "megawatt|megawatts|мвт|мегаватт"),
    u(Power, 1e-3, "mW", "milliwatt|milliwatts|милливатт"),
    u(Power, 745.699_871_582_27, "hp", "horsepower"),
    u(Power, 735.498_75, "cv", "ps|metric hp|cavalo|cavalos|cavalo-vapor|caballo|caballos|pferdestärke|pferdestärken|ch|л.с.|лс|л. с.|к.с."),

    u(Angle, 1.0, "°", "º|deg|degs|degree|degrees|grau|graus|grado|grados|grad|degré|degrés|градус|градуса|градусов|градусах|градусів"),
    u(Angle, 180.0 / PI, "rad", "radian|radians|radiano|radianos|radián|radianes|radiant|рад|радиан|радиана|радиан|радианах"),
    u(Angle, 0.9, "gon", "gradian|gradians|град"),
    u(Angle, 1.0 / 60.0, "arcmin", "'|arcminute|arcminutes"),
    u(Angle, 1.0 / 3600.0, "arcsec", "\"|arcsecond|arcseconds"),
    u(Angle, 360.0, "turn", "turns|revolution|revolutions|volta|voltas|оборот|оборота|оборотов|оборотах"),
];

/// Between what is and what is wanted.
const INTO: [&str; 16] = ["in", "to", "into", "as", "=", "->", "→", "em", "para", "en", "a", "à", "nach", "zu", "в", "у"];

/// The units of this name; a name can be of two kinds ("m", "oz", "'"). The spelling of the sign decides where only the case
/// differs (mW and MW).
fn named(name: &str) -> Vec<&'static Unit> {
    let lower = name.to_lowercase();
    let exact: Vec<&Unit> = UNITS.iter().filter(|x| x.sign == name).collect();
    // "mw" typed small: the first in the list, the bigger one
    let any = UNITS.iter().filter(|x| x.sign.to_lowercase() == lower || x.names.split('|').any(|n| n == lower));
    let mut out = exact;
    for x in any {
        if !out.iter().any(|o| o.kind == x.kind) {
            out.push(x);
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Token {
    Number(f64),
    Word(String),
}

fn tokens(s: &str) -> Option<Vec<Token>> {
    let t: Vec<char> = s.chars().map(|c| match c { '′' | '’' => '\'', '″' | '”' => '"', '−' => '-', c => c }).collect();
    let (mut out, mut i) = (vec![], 0);
    while i < t.len() {
        let from = i;
        let digit = |i: usize| t.get(i).is_some_and(char::is_ascii_digit);
        if t[i].is_whitespace() {
            i += 1;
        } else if digit(i) || (matches!(t[i], '.' | ',') && digit(i + 1)) {
            while digit(i) || (matches!(t.get(i), Some('.' | ',')) && digit(i + 1)) {
                i += 1;
            }
            let text: String = t[from..i].iter().collect();
            let n: f64 = winrust_common::numbers::points(&text, winrust_common::numbers::decimal_comma()).parse().ok()?;
            out.push(Token::Number(n));
        } else if matches!(t[i], '\'' | '"' | '=' | '→') {
            i += 1;
            out.push(Token::Word(t[from..i].iter().collect()));
        } else {
            // up to the next space, sign or number; the 2 of m2 belongs to the word, that of "5ft2in" does not
            while i < t.len() && !t[i].is_whitespace() && !matches!(t[i], '\'' | '"' | '=' | '→') {
                let power = i > from && matches!(t[i], '2' | '3') && t.get(i + 1).is_none_or(|c| !c.is_alphanumeric());
                if digit(i) && !power {
                    break;
                }
                i += 1;
            }
            out.push(Token::Word(t[from..i].iter().collect()));
        }
    }
    Some(out)
}

fn unit_name(t: &[Token]) -> Option<String> {
    let words: Option<Vec<&str>> = t.iter().map(|t| if let Token::Word(w) = t { Some(w.as_str()) } else { None }).collect();
    words.filter(|w| !w.is_empty()).map(|w| w.join(" "))
}

/// (the number, the sign of its unit) when the whole text is a conversion.
pub(super) fn convert(q: &str) -> Option<(f64, &'static str)> {
    let q = q.trim();
    let (negative, q) = match q.strip_prefix(['-', '−']) { Some(r) => (true, r), None => (false, q.strip_prefix('+').unwrap_or(q)) };
    if q.len() > 200 || !q.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == ',') {
        return None;
    }
    let t = tokens(q)?;
    // the last such word first: in "10 in in cm" the first one is the inch
    (1..t.len()).rev().find_map(|i| match &t[i] {
        Token::Word(w) if INTO.contains(&w.to_lowercase().as_str()) => {
            // "10 in cm": the inch and "in" are one word
            pair(&t[..i], &t[i + 1..], negative).or_else(|| pair(&t[..=i], &t[i + 1..], negative).filter(|r| w.eq_ignore_ascii_case("in") && r.1 != "in"))
        }
        _ => None,
    })
}

fn pair(from: &[Token], to: &[Token], negative: bool) -> Option<(f64, &'static str)> {
    let mut parts: Vec<(f64, Vec<&'static Unit>)> = vec![];
    let mut rest = from;
    while let [Token::Number(n), tail @ ..] = rest {
        let end = tail.iter().position(|t| matches!(t, Token::Number(_))).unwrap_or(tail.len());
        parts.push((*n, named(&unit_name(&tail[..end])?)));
        rest = &tail[end..];
    }
    let to = named(&unit_name(to)?);
    to.into_iter().find_map(|to| {
        // 5 ft 10 in, 1 h 30 min: each unit smaller than the one before
        let (mut sum, mut last) = (0.0, f64::INFINITY);
        for (n, units) in &parts {
            let x = units.iter().find(|x| x.kind == to.kind)?;
            if x.factor >= last || (to.kind == Temperature && last.is_finite()) {
                return None;
            }
            (sum, last) = (sum + if to.kind == Temperature { kelvin(*n * if negative { -1.0 } else { 1.0 }, x) } else { n * x.factor }, x.factor);
        }
        let v = if to.kind == Temperature { (sum - zero(to)) / to.factor } else { sum / to.factor * if negative { -1.0 } else { 1.0 } };
        (last.is_finite() && v.is_finite()).then_some((v, to.sign))
    })
}

/// Where the scale's zero is, in kelvins.
fn zero(x: &Unit) -> f64 {
    match x.sign { "°C" => 273.15, "°F" => 273.15 - 32.0 * 5.0 / 9.0, _ => 0.0 }
}

fn kelvin(n: f64, x: &Unit) -> f64 {
    n * x.factor + zero(x)
}

/// Ten digits: more would show the rounding of binary fractions, not the size of the thing.
pub(super) fn digits(x: f64) -> f64 {
    let x = if x.abs() < 1e-12 { 0.0 } else { x };
    format!("{x:.9e}").parse().unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(q: &str) -> String {
        convert(q).map_or("-".into(), |(n, s)| format!("{} {s}", crate::quick::num(digits(n))))
    }

    #[test]
    fn converts() {
        for (q, want) in [
            ("10 km in miles", "6.213711922 mi"), ("72 f to c", "22.22222222 °C"), ("5 ft 10 in in cm", "177.8 cm"), ("3 l em ml", "3000 ml"),
            ("10km=mi", "6.213711922 mi"), ("1 mi -> m", "1609.344 m"), ("1 mile → feet", "5280 ft"), ("5'10\" in cm", "177.8 cm"), ("5′10″ to m", "1.778 m"), ("5ft2in in cm", "157.48 cm"),
            ("10 in in cm", "25.4 cm"), ("10 in cm", "25.4 cm"), ("25.4 cm in in", "10 in"), ("2 inches in in", "2 in"), ("1 IN IN CM", "2.54 cm"),
            ("-40 f in c", "-40 °C"), ("0 k in °c", "-273.15 °C"), ("100 °C em fahrenheit", "212 °F"), ("37 c to k", "310.15 K"), ("−10 c in f", "14 °F"), ("32 f in c", "0 °C"),
            ("5 galões para litros", "18.92705892 l"), ("10 kilómetros a millas", "6.213711922 mi"), ("10 pulgadas en cm", "25.4 cm"),
            ("10 км в милях", "6.213711922 mi"), ("2 часа в минутах", "120 min"), ("5 фунтов в кг", "2.26796185 kg"), ("20 с в ф", "-"), ("20 с в фаренгейта", "68 °F"),
            ("100 m2 in sq ft", "1076.391042 ft²"), ("2 ha em metros quadrados", "20000 m²"), ("1 m^3 in l", "1000 l"),
            ("100 km/h in mph", "62.13711922 mph"), ("20 knots to km/h", "37.04 km/h"),
            ("90 m in h", "1.5 h"), ("1 h 30 min in s", "5400 s"), ("90 m in ft", "295.2755906 ft"), ("1 year in days", "365.2425 d"),
            ("8 oz in g", "226.796185 g"), ("8 oz in ml", "236.5882365 ml"), ("1 lb 8 oz in kg", "0.680388555 kg"),
            ("1 gb in mb", "1000 MB"), ("1 GiB in MiB", "1024 MiB"), ("1 TB in GiB", "931.3225746 GiB"), ("64 kib to b", "65536 B"), ("100 mbps in mb/s", "12.5 MB/s"), ("8 bit in byte", "1 B"),
            ("1 atm in psi", "14.69594878 psi"), ("32 psi in bar", "2.206322334 bar"), ("500 kcal in kj", "2092 kJ"), ("1 kwh to MJ", "3.6 MJ"),
            ("100 hp in kw", "74.56998716 kW"), ("1000 mW in W", "1 W"), ("1 MW in kW", "1000 kW"), ("180 deg in rad", "3.141592654 rad"), ("90 graus em radianos", "1.570796327 rad"),
            (".5 km in m", "500 m"), ("1,5 km in m", "1500 m"), ("1,234,567 m in km", "1234.567 km"), ("  3   km   to   m  ", "3000 m"), ("0 m in ft", "0 ft"), ("-3 km in m", "-3000 m"),
            ("1 nm in m", "1*10^-9 m"),
        ] {
            assert_eq!(c(q), want, "{q}");
        }
    }

    #[test]
    fn a_file_search_is_not_a_conversion() {
        for q in ["", "10", "km in miles", "10 km", "10 km in", "in 10 km", "10 km in kg", "10 km in miles.txt", "7 days to die", "2 in 1", "24 to 30", "5 c in f sharp", "10 m to go",
            "report 10 km in miles", "10 km in 5 miles", "10 km miles", "3 a.m", "10 in 5 ft in cm", "5 c 3 c in f", "10 km 5 kg in m", "1.2.3 km in m", "9 to 5", "4 in a row", "'", "1 = 1", "🙂 km in m", "1🙂 in m",
            "2 fast 2 furious", "10 in", "10 in in", "5 in to"] {
            assert_eq!(c(q), "-", "{q}");
        }
        assert_eq!(c(&format!("{} km in m", "9".repeat(400))), "-");
        assert_eq!(c(&"1 in ".repeat(39)), "-");
    }

    #[test]
    fn no_name_means_two_units_of_a_kind() {
        for (i, a) in UNITS.iter().enumerate() {
            let names = |x: &Unit| x.names.split('|').filter(|n| !n.is_empty()).map(String::from).chain([x.sign.to_lowercase()]).collect::<Vec<_>>();
            for n in names(a) {
                assert_eq!(n, n.to_lowercase(), "names are looked up in lower case");
                for b in UNITS[i + 1..].iter().filter(|b| b.kind == a.kind) {
                    assert!(!names(b).contains(&n) || n == "mw", "{n}: {} and {}", a.sign, b.sign);
                }
            }
        }
    }
}
