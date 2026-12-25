//! What a TZID means: a Windows time zone, else the VTIMEZONE the file brings along. Pure; Windows itself is behind `Clock`.

use super::{lex::ZoneDef, time::{DAY, Zone}};

/// The PC's time zones.
pub(super) trait Clock {
    /// UTC of `wall` in a zone by its Windows name; None: no such zone.
    fn utc(&self, windows_zone: &str, wall: i64) -> Option<i64>;
    /// The local clock at `utc`.
    fn local(&self, utc: i64) -> i64;
}

/// The file's zones, ready for the times from one day to another.
pub(super) struct Zones<'a> {
    clock: &'a dyn Clock,
    list: Vec<Named>,
}

struct Named {
    windows: String,
    own: Vec<(i64, i32)>, // when the clocks change, by the clock before the change, and their offset from then on
    before: i32,
}

impl<'a> Zones<'a> {
    pub(super) fn new(defs: &[ZoneDef], clock: &'a dyn Clock, a: i32, b: i32, budget: &mut u32) -> Zones<'a> {
        let list = defs.iter().map(|z| {
            let mut own: Vec<(i64, i32, i32)> = vec![];
            for on in &z.onsets {
                let Some(start) = on.start else { continue };
                let days = on.rule.as_ref().map_or_else(|| vec![start.day], |r| {
                    // two years back from `a` or the rule's end: the change that still holds then
                    let last = r.until.map_or(a, |u| u.day.min(a));
                    r.days(start.day, last - 800, b, budget)
                });
                own.extend(days.into_iter().map(|d| (d as i64 * DAY + start.secs.unwrap_or(0) as i64, on.to, on.from)));
            }
            own.sort_unstable();
            Named { windows: windows_name(&z.name), before: own.first().map_or(0, |o| o.2), own: own.into_iter().map(|o| (o.0, o.1)).collect() }
        }).collect();
        Zones { clock, list }
    }

    /// UTC of a wall time; None for the local clock and for a zone nobody knows, which is read as the local one.
    pub(super) fn utc(&self, zone: Zone, wall: i64) -> Option<i64> {
        let z = match zone {
            Zone::Utc => return Some(wall),
            Zone::Local => return None,
            Zone::Named(i) => self.list.get(i as usize)?,
        };
        self.clock.utc(&z.windows, wall).or_else(|| {
            let last = z.own.partition_point(|o| o.0 <= wall);
            (!z.own.is_empty()).then(|| wall - if last == 0 { z.before } else { z.own[last - 1].1 } as i64)
        })
    }

    /// The local clock when the clock of `zone` shows `wall`.
    pub(super) fn local(&self, zone: Zone, wall: i64) -> i64 {
        self.utc(zone, wall).map_or(wall, |u| self.clock.local(u))
    }

    pub(super) fn to_local(&self, utc: i64) -> i64 {
        self.clock.local(utc)
    }
}

/// The Windows name of an IANA zone, also of one with a vendor's prefix ("/mozilla.org/20050126_1/Europe/Berlin"); anything
/// else comes back as it is: Outlook writes Windows' own names.
pub(super) fn windows_name(tzid: &str) -> String {
    let id = tzid.trim_matches(['/', '"', ' ']);
    let parts: Vec<&str> = id.split('/').collect();
    for n in [3, 2, 1] {
        if parts.len() >= n {
            let tail = parts[parts.len() - n..].join("/");
            if let Some((w, _)) = IANA.iter().find(|(_, names)| names.split(' ').any(|i| i.eq_ignore_ascii_case(&tail))) {
                return w.to_string();
            }
        }
    }
    id.to_string()
}

/// From Unicode CLDR's windowsZones, without the places nobody's calendar names.
const IANA: &[(&str, &str)] = &[
    ("UTC", "UTC Etc/UTC GMT Etc/GMT Zulu Universal"),
    ("Hawaiian Standard Time", "Pacific/Honolulu US/Hawaii"),
    ("Alaskan Standard Time", "America/Anchorage US/Alaska"),
    ("Pacific Standard Time", "America/Los_Angeles America/Vancouver US/Pacific PST8PDT"),
    ("Pacific Standard Time (Mexico)", "America/Tijuana"),
    ("US Mountain Standard Time", "America/Phoenix US/Arizona MST"),
    ("Mountain Standard Time", "America/Denver America/Edmonton America/Boise US/Mountain MST7MDT"),
    ("Central Standard Time", "America/Chicago America/Winnipeg America/Matamoros US/Central CST6CDT"),
    ("Central America Standard Time", "America/Guatemala America/Costa_Rica America/El_Salvador America/Managua America/Tegucigalpa"),
    ("Central Standard Time (Mexico)", "America/Mexico_City America/Monterrey"),
    ("Canada Central Standard Time", "America/Regina"),
    ("SA Pacific Standard Time", "America/Bogota America/Lima America/Guayaquil America/Panama America/Jamaica America/Rio_Branco EST"),
    ("Eastern Standard Time (Mexico)", "America/Cancun"),
    ("Eastern Standard Time", "America/New_York America/Toronto America/Detroit America/Montreal US/Eastern EST5EDT"),
    ("US Eastern Standard Time", "America/Indiana/Indianapolis America/Indianapolis"),
    ("Cuba Standard Time", "America/Havana"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("Paraguay Standard Time", "America/Asuncion"),
    ("Atlantic Standard Time", "America/Halifax Atlantic/Bermuda"),
    ("Central Brazilian Standard Time", "America/Cuiaba America/Campo_Grande"),
    ("SA Western Standard Time", "America/La_Paz America/Manaus America/Puerto_Rico America/Santo_Domingo America/Porto_Velho America/Boa_Vista"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Newfoundland Standard Time", "America/St_Johns"),
    ("E. South America Standard Time", "America/Sao_Paulo Brazil/East"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires America/Buenos_Aires"),
    ("SA Eastern Standard Time", "America/Cayenne America/Fortaleza America/Recife America/Belem America/Maceio America/Santarem"),
    ("Bahia Standard Time", "America/Bahia"),
    ("Montevideo Standard Time", "America/Montevideo"),
    ("UTC-02", "America/Noronha Etc/GMT+2"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("Cape Verde Standard Time", "Atlantic/Cape_Verde"),
    ("GMT Standard Time", "Europe/London Europe/Dublin Europe/Lisbon Atlantic/Canary Atlantic/Madeira GB WET"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik Africa/Abidjan Africa/Accra Africa/Dakar"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("W. Europe Standard Time", "Europe/Berlin Europe/Amsterdam Europe/Rome Europe/Vienna Europe/Zurich Europe/Stockholm Europe/Oslo Europe/Luxembourg Europe/Monaco Europe/Malta Arctic/Longyearbyen"),
    ("Central Europe Standard Time", "Europe/Budapest Europe/Prague Europe/Bratislava Europe/Belgrade Europe/Ljubljana Europe/Tirane"),
    ("Romance Standard Time", "Europe/Paris Europe/Madrid Europe/Brussels Europe/Copenhagen CET MET"),
    ("Central European Standard Time", "Europe/Warsaw Europe/Zagreb Europe/Sarajevo Europe/Skopje"),
    ("W. Central Africa Standard Time", "Africa/Lagos Africa/Algiers Africa/Tunis Africa/Luanda"),
    ("GTB Standard Time", "Europe/Bucharest Europe/Athens Asia/Nicosia"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev Europe/Kyiv Europe/Helsinki Europe/Riga Europe/Sofia Europe/Tallinn Europe/Vilnius EET"),
    ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("South Africa Standard Time", "Africa/Johannesburg Africa/Harare Africa/Maputo"),
    ("Israel Standard Time", "Asia/Jerusalem Asia/Tel_Aviv"),
    ("Middle East Standard Time", "Asia/Beirut"),
    ("Jordan Standard Time", "Asia/Amman"),
    ("Syria Standard Time", "Asia/Damascus"),
    ("Turkey Standard Time", "Europe/Istanbul Asia/Istanbul Turkey"),
    ("Arab Standard Time", "Asia/Riyadh Asia/Kuwait Asia/Qatar Asia/Bahrain"),
    ("Arabic Standard Time", "Asia/Baghdad"),
    ("Belarus Standard Time", "Europe/Minsk"),
    ("Russian Standard Time", "Europe/Moscow Europe/Simferopol W-SU"),
    ("E. Africa Standard Time", "Africa/Nairobi Africa/Addis_Ababa Africa/Kampala"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Arabian Standard Time", "Asia/Dubai Asia/Muscat"),
    ("Azerbaijan Standard Time", "Asia/Baku"),
    ("Russia Time Zone 3", "Europe/Samara"),
    ("Georgian Standard Time", "Asia/Tbilisi"),
    ("Caucasus Standard Time", "Asia/Yerevan"),
    ("Afghanistan Standard Time", "Asia/Kabul"),
    ("West Asia Standard Time", "Asia/Tashkent"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("India Standard Time", "Asia/Kolkata Asia/Calcutta"),
    ("Sri Lanka Standard Time", "Asia/Colombo"),
    ("Nepal Standard Time", "Asia/Kathmandu Asia/Katmandu"),
    ("Central Asia Standard Time", "Asia/Bishkek"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Omsk Standard Time", "Asia/Omsk"),
    ("Myanmar Standard Time", "Asia/Yangon Asia/Rangoon"),
    ("SE Asia Standard Time", "Asia/Bangkok Asia/Ho_Chi_Minh Asia/Saigon Asia/Jakarta"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("North Asia Standard Time", "Asia/Krasnoyarsk"),
    ("China Standard Time", "Asia/Shanghai Asia/Hong_Kong Asia/Macau PRC"),
    ("North Asia East Standard Time", "Asia/Irkutsk"),
    ("Singapore Standard Time", "Asia/Singapore Asia/Kuala_Lumpur Asia/Manila"),
    ("W. Australia Standard Time", "Australia/Perth"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar"),
    ("Tokyo Standard Time", "Asia/Tokyo Japan"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"),
    ("Cen. Australia Standard Time", "Australia/Adelaide"),
    ("AUS Central Standard Time", "Australia/Darwin"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("AUS Eastern Standard Time", "Australia/Sydney Australia/Melbourne Australia/Canberra"),
    ("Tasmania Standard Time", "Australia/Hobart"),
    ("West Pacific Standard Time", "Pacific/Guam Pacific/Port_Moresby"),
    ("Vladivostok Standard Time", "Asia/Vladivostok"),
    ("Magadan Standard Time", "Asia/Magadan"),
    ("Russia Time Zone 11", "Asia/Kamchatka"),
    ("New Zealand Standard Time", "Pacific/Auckland NZ"),
    ("Fiji Standard Time", "Pacific/Fiji"),
    ("Tonga Standard Time", "Pacific/Tongatapu"),
    ("Samoa Standard Time", "Pacific/Apia"),
];
