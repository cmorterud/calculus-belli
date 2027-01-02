//! The website's identity (`data/site.toml`): the game's name, the site's address and how it is
//! described, kept in one place so that renaming the game on the web is one edit. From it come
//! every page's search title, description, canonical address, link preview (Open Graph and
//! Twitter cards) and structured data, the sitemap and robots.txt (`examples/site.rs`), and the
//! landing page's `__SITE_*__` placeholders, filled in when the site is published. See
//! docs/website-seo.md.
use std::fmt::Write as _;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::unit_database::escape;

/// The site's settings, as `data/site.toml` gives them.
#[derive(Debug, Clone, Deserialize)]
pub struct Site {
    pub name: String,
    /// The motto, shown beside the name.
    pub motto: String,
    /// The published site's address, ending in a slash.
    pub url: String,
    pub tagline: String,
    pub description: String,
    /// The link preview picture, relative to `url`.
    pub image: String,
    pub image_alt: String,
    pub author: String,
    pub author_url: String,
    pub source: String,
    pub license: String,
    pub genre: Vec<String>,
    /// The GoatCounter address published pages report a page view to.
    pub counter: String,
    pub quick_match: QuickMatch,
    pub accounts: Accounts,
    pub lobby: Lobby,
    pub live_watching: LiveWatching,
}

/// Watching online matches as they are played (server/src/watch.ts): whether players are offered the
/// link to theirs.
#[derive(Debug, Clone, Deserialize)]
pub struct LiveWatching {
    pub on: bool,
}

/// Signing in to keep a match history and a rating (server/src/accounts.ts): whether the site has it.
#[derive(Debug, Clone, Deserialize)]
pub struct Accounts {
    pub on: bool,
}

/// The one screen to set up any match (assets/web/lobby.js): whether the site's Play links open it.
#[derive(Debug, Clone, Deserialize)]
pub struct Lobby {
    pub on: bool,
}

/// Finding a player an online opponent (server/src/quick.ts): whether the site has it, and its maps.
#[derive(Debug, Clone, Deserialize)]
pub struct QuickMatch {
    pub on: bool,
    pub maps: Vec<String>,
}

impl QuickMatch {
    /// What the server needs to make a match (`quick-match.json`): which version of the game the
    /// site has, since every player loads that one for the match, and the maps. Without the file
    /// there is no Quick Match.
    pub fn json(&self, units_hash: u64) -> String {
        let maps: Vec<crate::replay::MapRef> = self.maps.iter().map(|name| if name == "skirmish" { crate::replay::MapRef::Skirmish } else { crate::replay::MapRef::Bundled { name: name.clone() } }).collect();
        serde_json::json!({ "version": crate::net::protocol::build_version(units_hash), "maps": maps }).to_string()
    }

}

/// A page with what it has between `<!--part-->` and `<!--/part-->` kept if that part is `on`, and
/// taken out if it is not.
fn with_part(html: &str, part: &str, on: bool) -> String {
    let (open, close) = (format!("<!--{part}-->"), format!("<!--/{part}-->"));
    let mut pieces = html.split(open.as_str());
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let (about, rest) = piece.split_once(close.as_str()).unwrap_or_else(|| panic!("each {open} has its {close}"));
        if on {
            out.push_str(about);
        }
        out.push_str(rest);
    }
    out
}

/// The site's settings, read once from `data/site.toml` as built into the game.
pub fn site() -> &'static Site {
    static SITE: OnceLock<Site> = OnceLock::new();
    SITE.get_or_init(|| toml::from_str(include_str!("../data/site.toml")).expect("data/site.toml parses"))
}

/// One page of the site, for its head: where it is (relative to the site's address, "" for the
/// landing page) and what search results and link previews say of it.
pub struct PageMeta<'a> {
    pub path: &'a str,
    /// The page's own title; the site's name follows it.
    pub title: &'a str,
    pub description: &'a str,
}

impl Site {
    /// A page with the parts of the site that are off taken out of it. `no-accounts` is for what is
    /// so only while there are none.
    fn with_parts(&self, html: &str) -> String {
        let html = with_part(html, "quick-match", self.quick_match.on);
        with_part(&with_part(&html, "accounts", self.accounts.on), "no-accounts", !self.accounts.on)
    }

    /// The page's full address.
    pub fn address(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }

    /// The tags for a page's head: title, description, canonical address, link previews, and a
    /// breadcrumb trail back to the landing page as structured data.
    pub fn head(&self, page: &PageMeta) -> String {
        let title = format!("{} | {}", page.title, self.name);
        let address = self.address(page.path);
        let mut out = String::new();
        let _ = writeln!(out, "<title>{}</title>", escape(&title));
        out.push_str(&self.common_tags(&title, page.description, &address, "website"));
        let crumbs = format!(
            r#"{{"@context":"https://schema.org","@type":"BreadcrumbList","itemListElement":[{{"@type":"ListItem","position":1,"name":{},"item":{}}},{{"@type":"ListItem","position":2,"name":{},"item":{}}}]}}"#,
            json(&self.name),
            json(&self.url),
            json(page.title),
            json(&address)
        );
        let _ = writeln!(out, "<script type=\"application/ld+json\">{crumbs}</script>");
        out
    }

    /// Description, canonical address, Open Graph and Twitter card tags.
    fn common_tags(&self, title: &str, description: &str, address: &str, kind: &str) -> String {
        let image = self.address(&self.image);
        let (title, description, address, image, alt, name) = (escape(title), escape(description), escape(address), escape(&image), escape(&self.image_alt), escape(&self.name));
        let mut out = String::new();
        let _ = writeln!(out, "<meta name=\"description\" content=\"{description}\">");
        let _ = writeln!(out, "<link rel=\"canonical\" href=\"{address}\">");
        let _ = writeln!(out, "<meta property=\"og:type\" content=\"{kind}\">");
        let _ = writeln!(out, "<meta property=\"og:site_name\" content=\"{name}\">");
        let _ = writeln!(out, "<meta property=\"og:url\" content=\"{address}\">");
        let _ = writeln!(out, "<meta property=\"og:title\" content=\"{title}\">");
        let _ = writeln!(out, "<meta property=\"og:description\" content=\"{description}\">");
        let _ = writeln!(out, "<meta property=\"og:image\" content=\"{image}\">");
        out.push_str("<meta property=\"og:image:width\" content=\"1200\">\n<meta property=\"og:image:height\" content=\"630\">\n");
        let _ = writeln!(out, "<meta property=\"og:image:alt\" content=\"{alt}\">");
        out.push_str("<meta name=\"twitter:card\" content=\"summary_large_image\">\n");
        let _ = writeln!(out, "<meta name=\"twitter:title\" content=\"{title}\">");
        let _ = writeln!(out, "<meta name=\"twitter:description\" content=\"{description}\">");
        let _ = writeln!(out, "<meta name=\"twitter:image\" content=\"{image}\">");
        let _ = writeln!(out, "<meta name=\"twitter:image:alt\" content=\"{alt}\">");
        out
    }

    /// The landing page's structured data: the game, playable free in a browser, and the site.
    pub fn game_json_ld(&self) -> String {
        let genre: Vec<String> = self.genre.iter().map(|genre| json(genre)).collect();
        format!(
            concat!(
                r#"{{"@context":"https://schema.org","@graph":["#,
                r#"{{"@type":"WebSite","@id":{url_id},"url":{url},"name":{name},"description":{description},"inLanguage":"en"}},"#,
                r#"{{"@type":["VideoGame","WebApplication"],"@id":{game_id},"name":{name},"url":{url},"description":{description},"image":{image},"#,
                r#""genre":[{genre}],"gamePlatform":"Web browser","applicationCategory":"GameApplication","operatingSystem":"Any (a browser with WebGPU or WebGL2)","#,
                r#""playMode":["SinglePlayer","MultiPlayer"],"isAccessibleForFree":true,"offers":{{"@type":"Offer","price":"0","priceCurrency":"USD"}},"#,
                r#""author":{{"@type":"Person","name":{author},"url":{author_url}}},"license":{license},"#,
                r#""sameAs":[{source}],"isPartOf":{{"@id":{url_id}}}}}"#,
                r#"]}}"#
            ),
            url_id = json(&format!("{}#website", self.url)),
            game_id = json(&format!("{}#game", self.url)),
            url = json(&self.url),
            name = json(&self.name),
            description = json(&self.description),
            image = json(&self.address(&self.image)),
            genre = genre.join(","),
            author = json(&self.author),
            author_url = json(&self.author_url),
            license = json(&self.license),
            source = json(&self.source),
        )
    }

    /// The visitor-count script (GoatCounter: no cookies, no personal data) every published page
    /// carries at the end of its body.
    pub fn counter_tag(&self) -> String {
        format!("<script data-goatcounter=\"{}\" async src=\"https://gc.zgo.at/count.js\"></script>", escape(&self.counter))
    }

    /// A page in a folder of its own with the counting scripts: the player counts' in its head,
    /// before anything else runs (assets/web/player-counts.js, which also turns GoatCounter off for
    /// whoever wants that), and GoatCounter's just before its body ends.
    pub fn with_counter(&self, html: &str) -> String {
        let html = &html.replacen("</head>", "<script src=\"../player-counts.js\" data-counts=\"on\"></script>\n</head>", 1);
        match html.rfind("</body>") {
            Some(end) => format!("{}{}\n{}", &html[..end], self.counter_tag(), &html[end..]),
            None => format!("{html}{}", self.counter_tag()),
        }
    }

    /// The landing page with its placeholders filled: `__SITE_NAME__`, `__SITE_TITLE__` (the
    /// search result title), `__SITE_DESCRIPTION__`, `__SITE_HEAD__` (canonical address, link
    /// previews and structured data), `__SITE_URL__` and `<!--__SITE_COUNTER__-->` (the
    /// visitor-count script, left out of local builds).
    pub fn fill_landing(&self, html: &str) -> String {
        let title = format!("{}: {}", self.name, self.tagline);
        let mut head = self.common_tags(&title, &self.description, &self.url, "website");
        let _ = write!(head, "<script type=\"application/ld+json\">{}</script>", self.game_json_ld().replace("</", "<\\/"));
        self.with_parts(html).replace("<!--__SITE_HEAD__-->", &head)
            .replace("__SITE_TITLE__", &escape(&title))
            .replace("__SITE_DESCRIPTION__", &escape(&self.description))
            .replace("__SITE_NAME__", &escape(&self.name))
            .replace("__SITE_URL__", &escape(&self.url))
            .replace("__SITE_COUNTS__", "on")
            .replace("__SITE_LOBBY__", if self.lobby.on { "on" } else { "off" })
            .replace("__SITE_WATCHING__", if self.live_watching.on { "on" } else { "off" })
            .replace("<!--__SITE_COUNTER__-->", &self.counter_tag())
    }

    /// The privacy page (assets/web/privacy.html), for `privacy/`.
    pub fn privacy_page(&self) -> String {
        let text = self.with_parts(include_str!("../assets/web/privacy.html")).replace("__SITE_NAME__", &escape(&self.name)).replace("__SITE_AUTHOR__", &escape(&self.author));
        let head = self.head(&PageMeta { path: "privacy/", title: "Privacy", description: &format!("What {}'s website counts and keeps, for how long, and how to turn it off. {}", self.name, if self.accounts.on { "No ads, no account needed, and a cookie only if you sign in." } else { "No accounts, no ads and no cookies." }) });
        into_folder(&self.text_page(&head, &text, ""))
    }

    /// The page to sign in on, with a player's own matches and the public ratings
    /// (assets/web/ratings.html), for `ratings/`.
    pub fn ratings_page(&self, db: &crate::sim::blueprints::BlueprintDb) -> String {
        let factions: Vec<String> = db.factions().iter().map(|faction| format!("{}:{}", json(&faction.key), json(&faction.name))).collect();
        let text = include_str!("../assets/web/ratings.html").replace("__FACTIONS__", &format!("{{{}}}", factions.join(",")));
        let head = self.head(&PageMeta { path: "ratings/", title: "Ratings and match history", description: &format!("{} players' ratings from online matches, and your own match history if you sign in. Signing in is optional.", self.name) });
        into_folder(&self.text_page(&head, &text, "ratings/"))
    }

    /// The owner's private page of player counts (assets/web/counts.html), for `counts/`, with the
    /// guide's steps named. Search engines are asked to leave it out, and no script but its own runs
    /// there: Cloudflare adds its Web Analytics to every page, which would send on the address, key and all.
    pub fn counts_page(&self, db: &crate::sim::blueprints::BlueprintDb) -> String {
        let steps: Vec<String> = crate::sim::lessons::first_match().step.iter().map(|step| json(&step_name(step, db))).collect();
        let text = include_str!("../assets/web/counts.html").replace("__GUIDE_STEPS__", &format!("[{}]", steps.join(",")));
        let head = format!("<title>Player counts | {}</title>\n<meta name=\"robots\" content=\"noindex\">\n<meta name=\"referrer\" content=\"no-referrer\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'unsafe-inline'; connect-src 'self'\">\n", escape(&self.name));
        into_folder(&self.text_page(&head, &text, ""))
    }

    /// A page of text in the site's look.
    fn text_page(&self, head: &str, text: &str, path: &str) -> String {
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n{head}<link rel=\"icon\" type=\"image/png\" href=\"thumbnail.png\">\n<link rel=\"stylesheet\" href=\"site.css\">\n</head>\n<body class=\"plain\">\n{}{text}{}</body>\n</html>\n",
            header_of(path, self.accounts.on),
            footer()
        )
    }

    /// The site's address as people write it: no scheme and no closing slash.
    pub fn bare_address(&self) -> &str {
        let url = self.url.strip_prefix("https://").unwrap_or(&self.url);
        url.strip_suffix('/').unwrap_or(url)
    }

    /// The sitemap: the pages a search engine should know, all under the site's address.
    pub fn sitemap(&self, paths: &[&str], last_modified: Option<&str>) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for path in paths {
            let _ = write!(out, "  <url><loc>{}</loc>", escape(&self.address(path)));
            if let Some(date) = last_modified {
                let _ = write!(out, "<lastmod>{}</lastmod>", escape(date));
            }
            out.push_str("</url>\n");
        }
        out.push_str("</urlset>\n");
        out
    }

    /// robots.txt: everything may be crawled, and here is the sitemap. Crawlers read it only at
    /// the root of a domain, so it counts once the site has a domain of its own.
    pub fn robots(&self) -> String {
        format!("User-agent: *\nAllow: /\n\nSitemap: {}\n", self.address("sitemap.xml"))
    }
}

/// A guide's step in a few words, for the counts page.
fn step_name(step: &crate::sim::lessons::Step, db: &crate::sim::blueprints::BlueprintDb) -> String {
    use crate::sim::lessons::Goal;
    let unit = step.unit.as_deref().and_then(|key| db.find(key)).map_or_else(|| "units".to_string(), |id| db.get(id).name.clone());
    match step.goal {
        Goal::Select => format!("Select the {unit}"),
        Goal::Have => format!("{} x {unit}", step.count.unwrap_or(1)),
        Goal::Win => "Attack and win".to_string(),
        goal => format!("{goal:?}"),
    }
}

/// A string as JSON.
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            letter if (letter as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", letter as u32);
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// The line at the foot of the site's pages other than the landing page, whose own footer says
/// more. Shared replays' pages have the same (server/src/replays.ts).
pub fn footer() -> &'static str {
    "<footer class=\"sitefoot\"><a href=\"./privacy/\">Privacy</a><a href=\"mailto:contact@calculusbelli.com\">Contact</a></footer>\n"
}

/// The bar along the top of the pages the game writes, the same as the landing page's
/// (index.html), with the page it is on (`units/` or `scenarios/`) marked. Styled by
/// `assets/web/site.css`.
pub fn header(current: &str) -> String {
    header_of(current, site().accounts.on)
}

fn header_of(current: &str, accounts: bool) -> String {
    const LINKS: [(&str, &str, &str); 6] = [("?tutorial", "", "Tutorial"), ("?campaign", "", "Campaign"), ("./#watch", "", "Watch"), ("?scenarios", "scenarios/", "Scenarios"), ("?units", "units/", "Units"), ("./ratings/", "ratings/", "Ratings")];
    let mut out = format!(
        "<header class=\"sitebar\"><div>\n<a class=\"brand\" href=\"./\"><img src=\"thumbnail.png\" alt=\"\" width=\"30\" height=\"30\">{}</a>\n<nav id=\"site-nav\" aria-label=\"Main\" popover>",
        escape(&site().name)
    );
    for (address, page, name) in LINKS.into_iter().filter(|(_, page, _)| accounts || *page != "ratings/") {
        let mark = if !page.is_empty() && page == current { " aria-current=\"page\"" } else { "" };
        let _ = write!(out, "<a href=\"{address}\"{mark}>{name}</a>");
    }
    out.push_str("</nav>\n<a class=\"cta\" href=\"./#play\">Play</a>\n<button class=\"menu\" type=\"button\" popovertarget=\"site-nav\" aria-label=\"Menu\"><svg width=\"22\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" aria-hidden=\"true\"><path d=\"M1 2h20M1 8h20M1 14h20\"/></svg></button>\n</div></header>\n");
    out
}

/// A page the game writes (`?units`, `?scenarios`) moved into its own folder of the site
/// (`units/`, `scenarios/`), where it is plain HTML a search engine reads without running the
/// game: its links back into the site, the game's addresses and its pictures, go up a folder.
pub fn into_folder(html: &str) -> String {
    html.replace("href=\"./", "href=\"../")
        .replace("href=\"?units\"", "href=\"../units/\"")
        .replace("href=\"?scenarios\"", "href=\"../scenarios/\"")
        .replace("href=\"?units#", "href=\"../units/#")
        .replace("href=\"?", "href=\"../?")
        .replace("\"?scenario=", "\"../?scenario=")
        .replace("'?scenario=' +", "'../?scenario=' +")
        .replace("href=\"site.css\"", "href=\"../site.css\"")
        .replace("=\"thumbnail.png\"", "=\"../thumbnail.png\"")
        .replace("url(\"portraits", "url(\"../portraits")
}

/// `assets/web/map-starts.js`, which tells the lobby where the starts are on each map: the bundled
/// ones by name, and the generated ones by kind, size and players, as only those and lots of water
/// move their starts. `at` has them in the order of their numbers, in thousandths of the map from the
/// west and from the north, and `usual` each player's number for each count of players a side.
/// `examples/map_starts.rs` writes it.
pub fn map_starts_script() -> String {
    use crate::replay::MapRef;
    use crate::sim::maps::{self, Choices, MapSettings};
    let mut listed: Vec<(String, MapRef, Vec<usize>)> = vec![("skirmish".into(), MapRef::Skirmish, vec![1])];
    listed.extend(maps::BUNDLED.into_iter().map(|name| (name.to_string(), MapRef::Bundled { name: name.into() }, maps::team_sizes(name))));
    for kind in MapSettings::KINDS {
        for size_km in MapSettings::SIZES_KM {
            for players in (2..=MapSettings::most_players(size_km)).step_by(2) {
                for lots in [false, true] {
                    // The passes are dry, and only the lake pushes its starts about.
                    if lots && kind != "central_lake" {
                        continue;
                    }
                    let choices = Choices { kind: kind.into(), size_km: Some(size_km), players: Some(players), water: lots.then(|| "lots".into()), ..Choices::default() };
                    let sizes = MapSettings::chosen(&choices).expect("a map the generator makes").team_sizes();
                    listed.push((format!("{kind}.{size_km}.{players}{}", if lots { ".lots" } else { "" }), MapRef::Generated { choices }, sizes));
                }
            }
        }
    }
    let mut out = "// Written by examples/map_starts.rs: where each map's starts are (map_starts_script in src/site.rs).\nwindow.mapStarts = {\n".to_string();
    for (name, map, sizes) in listed {
        let source = map.resolve(1).expect("a map the game has");
        let across = f64::from(source.map_units());
        let share = |units: f64| (units / across * 1_000.0).round() as i32;
        let at: Vec<String> = source.every_start().iter().map(|start| format!("[{},{}]", share(start.x.to_num()), 1_000 - share(start.y.to_num()))).collect();
        let usual: Vec<String> = sizes.into_iter().map(|per_team| format!("\"{per_team}\":{:?}", source.clone().teams(per_team).expect("one of its sizes").starts_taken())).collect();
        out.push_str(&format!("\"{name}\":{{\"at\":[{}],\"usual\":{{{}}}}},\n", at.join(","), usual.join(",").replace(", ", ",")));
    }
    out.push_str("};\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The site's Worker draws shared replays' pictures over its own copy of the maps' sizes and
    /// the factions' names.
    #[test]
    fn shared_replays_pages_know_the_maps_and_factions() {
        let worker = include_str!("../server/src/replays.ts");
        let skirmish = ("skirmish", crate::sim::scenario::SKIRMISH_MAP_UNITS);
        for (name, units) in crate::sim::maps::BUNDLED.into_iter().map(|name| (name, crate::sim::maps::bundled(name).unwrap().map_units)).chain([skirmish]) {
            assert!(worker.contains(&format!("[\"{name}\", {units}],")), "MAPS in server/src/replays.ts needs [\"{name}\", {units}]");
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/web/maps/{name}.png")).is_file(), "assets/web/maps needs {name}.png (examples/map_thumbnails.rs)");
        }
        let names: Vec<String> = crate::sim::blueprints::BlueprintDb::standard().factions().iter().map(|faction| format!("\"{}\"", faction.name)).collect();
        assert!(worker.contains(&format!("const FACTIONS = [{}];", names.join(", "))), "FACTIONS in server/src/replays.ts needs {names:?}");
        let ids: Vec<String> = crate::sim::blueprints::BlueprintDb::standard().factions().iter().map(|faction| format!("\"{}\"", faction.key)).collect();
        assert!(include_str!("../server/src/protocol.ts").contains(&format!("const FACTION_IDS = [{}];", ids.join(", "))), "FACTION_IDS in server/src/protocol.ts needs {ids:?}");
    }

    /// The Worker takes the AIs a match's host may pick by these, and the game plays them.
    #[test]
    fn the_worker_knows_the_ais() {
        let worker = include_str!("../server/src/protocol.ts");
        let list = |name: &str| -> Vec<String> {
            let (_, rest) = worker.split_once(&format!("const {name} = ")).unwrap_or_else(|| panic!("server/src/protocol.ts has {name}"));
            serde_json::from_str(rest.split_once(';').unwrap().0).unwrap()
        };
        let levels = list("AI_LEVELS");
        assert!(levels.len() == 5 && levels.iter().all(|level| crate::ai::Difficulty::from_name(level).is_some_and(|read| read.name() == level)), "{levels:?}");
        let strategies: Vec<String> = crate::ai_strategy::Strategy::all().iter().map(|strategy| strategy.id.clone()).chain(["random".to_string()]).collect();
        assert_eq!(list("AI_STRATEGIES"), strategies);
    }

    #[test]
    fn the_site_settings_read_and_the_address_ends_in_a_slash() {
        let site = site();
        assert!(site.url.starts_with("https://") && site.url.ends_with('/'), "{}", site.url);
        assert!((50..=170).contains(&site.description.len()), "description is {} characters", site.description.len());
        assert!(!site.motto.is_empty());
    }

    #[test]
    fn the_bare_address_drops_the_scheme_and_closing_slash() {
        let mut site = site().clone();
        site.url = "https://example.com/game/".into();
        assert_eq!(site.bare_address(), "example.com/game");
    }

    #[test]
    fn structured_data_is_json() {
        let site = site();
        for text in [site.game_json_ld(), site.head(&PageMeta { path: "units/", title: "Unit \"database\"", description: "x" })] {
            let json = text.split("application/ld+json\">").nth(1).map_or(text.as_str(), |rest| rest.split("</script>").next().unwrap());
            serde_json::from_str::<serde_json::Value>(json).unwrap_or_else(|error| panic!("{error}: {json}"));
        }
    }

    #[test]
    fn the_landing_page_has_every_placeholder_filled() {
        let landing = include_str!("../index.html");
        assert!(landing.contains("<!--__SITE_HEAD__-->") && landing.contains("<title>__SITE_TITLE__</title>"));
        let filled = site().fill_landing(landing);
        // The local build's fallback looks for the placeholders by name; nothing else may be left.
        let rest = filled.replace("startsWith('__SITE')", "").replace("'__SITE_TITLE__'", "").replace("'__SITE_NAME__'", "").replace("includes('__SITE_')", "");
        assert!(!rest.contains("__SITE_"), "a __SITE_ placeholder is left in index.html");
        assert_eq!(filled.matches("rel=\"canonical\"").count(), 1);
        assert_eq!(filled.matches("data-goatcounter").count(), 1, "the landing page counts visits once");
    }

    /// Its switch (data/site.toml) takes it out of every page, or puts it all in at once, the
    /// privacy page's part too.
    #[test]
    fn quick_match_is_on_every_page_or_on_none() {
        let with = |on| {
            let mut site = site().clone();
            site.quick_match.on = on;
            [site.fill_landing(include_str!("../index.html")), site.privacy_page()]
        };
        for page in with(false) {
            let page = page.to_lowercase();
            assert!(!page.contains("quick match") && !page.contains("quick-match") && !page.contains("#quick"), "Quick Match is off, and still on a page");
        }
        let [landing, privacy] = with(true);
        assert!(landing.contains("href=\"#quick\"") && landing.contains("data-view=\"quick\"") && landing.contains("src=\"quick-match.js\""));
        assert!(privacy.contains("<strong>Quick Match.</strong>"));
        assert!(!landing.contains("<!--quick-match-->") && !privacy.contains("quick-match-->"));
    }

    /// The same for accounts: off, every page says what is so without them, and on, the privacy page tells of them.
    #[test]
    fn accounts_are_on_every_page_or_on_none() {
        let with = |on| {
            let mut site = site().clone();
            site.accounts.on = on;
            [site.fill_landing(include_str!("../index.html")), site.privacy_page()]
        };
        let [landing, privacy] = with(false);
        for page in [&landing, &privacy] {
            let page = page.to_lowercase();
            assert!(!page.contains("ratings/") && !page.contains("sign in") && !page.contains("discord"), "accounts are off, and still on a page");
        }
        assert!(privacy.contains("sets no cookies") && privacy.contains("No accounts"));
        let [landing, privacy] = with(true);
        assert!(landing.contains("href=\"ratings/\"") && landing.contains("id=\"quick-account\""));
        assert!(privacy.contains("id=\"accounts\"") && !privacy.contains("sets no cookies") && !privacy.contains("No accounts"));
        assert!(!landing.contains("accounts-->") && !privacy.contains("accounts-->"));
    }

    #[test]
    fn the_ratings_page_names_the_factions_and_links_back_up() {
        let page = site().ratings_page(&crate::sim::blueprints::BlueprintDb::standard());
        assert!(page.contains("const FACTIONS = {\"garrison\":\"Garrison Corps\","), "{}", page.split("const FACTIONS").nth(1).unwrap_or_default().lines().next().unwrap_or_default());
        assert!(page.contains("href=\"../privacy/#accounts\"") && page.contains("href=\"../#quick\"") && !page.contains("href=\"./"));
    }

    /// Its switch (data/site.toml) is what the page's script reads; nothing else links to a match to
    /// watch. The privacy page tells of watching either way, as the server lets watchers in.
    #[test]
    fn watching_is_offered_only_when_it_is_on() {
        for on in [false, true] {
            let mut site = site().clone();
            site.live_watching.on = on;
            let page = site.fill_landing(include_str!("../index.html"));
            assert!(page.contains(&format!("<meta name=\"live-watching\" content=\"{}\">", if on { "on" } else { "off" })));
            assert!(!page.contains("__SITE_WATCHING__") && !page.contains("href=\"#try-watching"));
            assert!(site.privacy_page().contains("watch the match about 3 minutes behind"));
        }
    }

    /// The lobby numbers a map's starts as the game does, and shows them where they are.
    #[test]
    fn the_lobby_knows_every_maps_starts() {
        let kept = include_str!("../assets/web/map-starts.js");
        assert!(kept == map_starts_script(), "assets/web/map-starts.js is out of date: cargo run --release --example map_starts > assets/web/map-starts.js");
    }

    /// Its switch (data/site.toml) is what the page's script reads, and off leaves no link to it.
    #[test]
    fn the_lobby_is_linked_to_only_when_it_is_on() {
        for on in [false, true] {
            let mut site = site().clone();
            site.lobby.on = on;
            let page = site.fill_landing(include_str!("../index.html"));
            assert!(page.contains(&format!("<meta name=\"match-lobby\" content=\"{}\">", if on { "on" } else { "off" })));
            assert_eq!(page.matches("href=\"#lobby").count(), 0, "Play links go to #play, which the script turns into the lobby");
        }
    }

    #[test]
    fn quick_match_plays_maps_the_game_has() {
        let quick = &site().quick_match;
        let json: serde_json::Value = serde_json::from_str(&quick.json(7)).unwrap();
        assert_eq!(json["version"], crate::net::protocol::build_version(7));
        let maps: Vec<crate::replay::MapRef> = serde_json::from_value(json["maps"].clone()).unwrap();
        assert!(!maps.is_empty());
        for map in maps {
            let source = map.resolve(1).unwrap_or_else(|error| panic!("{error}"));
            let across = match &source {
                crate::sim::scenario::MapSource::Map(map) => map.map_units,
                _ => source.scenario_teams(1, 1).expect("a 1v1").world.config.map_units,
            };
            assert!(across <= 10_240, "{map:?} is over 10 km across, too big for a 1v1 between strangers");
        }
    }

    #[test]
    fn the_counter_goes_just_before_the_body_ends() {
        let site = site();
        assert!(site.counter.starts_with("https://") && site.counter.ends_with(".goatcounter.com/count"), "{}", site.counter);
        let page = site.with_counter("<html><body><p>x</p></body></html>");
        assert!(page.ends_with(&format!("{}\n</body></html>", site.counter_tag())), "{page}");
        assert!(site.counter_tag().contains("src=\"https://gc.zgo.at/count.js\""));
        let page = site.with_counter("<head></head><body></body>");
        assert!(page.find("player-counts.js").expect("both count") < page.find("count.js\"></script>\n</body>").expect("both count"), "the switch is read first: {page}");
    }

    #[test]
    fn every_page_links_the_privacy_page() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        for page in [crate::unit_database::page(&db), crate::scenario_page::page(&crate::sim::playtest_scenarios::all(), &db)] {
            assert!(into_folder(&page).contains("<a href=\"../privacy/\">Privacy</a>"));
        }
        assert!(include_str!("../index.html").contains("<a href=\"privacy/\">Privacy</a></li>"));
        assert_eq!(include_str!("../server/src/replays.ts").matches("${FOOTER}").count(), 2, "a shared replay's page, and the page for none");
        let page = site().privacy_page();
        assert!(!page.contains("__SITE_") && page.contains("id=\"counts-switch\""));
    }

    #[test]
    fn the_counts_page_names_the_guides_steps() {
        let page = site().counts_page(&crate::sim::blueprints::BlueprintDb::standard());
        assert!(page.contains("const STEPS = [\"Select the Command Rig\",\"2 x "), "{}", page.split("const STEPS").nth(1).unwrap_or_default().lines().next().unwrap_or_default());
        assert!(page.contains("noindex") && !page.contains("goatcounter"));
    }

    /// What a link reads as, for each link between two marks in a page.
    fn link_names(html: &str, from: &str, to: &str) -> Vec<String> {
        let part = html.split(from).nth(1).and_then(|rest| rest.split(to).next()).unwrap_or_else(|| panic!("the page has {from}"));
        part.split("<a ").skip(1).map(|link| link.split("</a>").next().unwrap().rsplit('>').next().unwrap().to_string()).collect()
    }

    #[test]
    fn every_page_has_the_landing_pages_header() {
        for accounts in [false, true] {
            let mut site = site().clone();
            site.accounts.on = accounts;
            let landing = link_names(&site.fill_landing(include_str!("../index.html")), "<nav id=\"site-nav\"", "</nav>");
            for page in ["units/", "scenarios/", "ratings/"].into_iter().take(if accounts { 3 } else { 2 }) {
                let header = header_of(page, accounts);
                assert_eq!(link_names(&header, "<nav id=\"site-nav\"", "</nav>"), landing);
                assert_eq!(header.matches("aria-current").count(), 1);
            }
        }
    }

    #[test]
    fn the_landing_pages_portraits_are_the_units_they_name() {
        // The sheet is 12 portraits wide (assets/portraits.txt lists them after its size).
        let index = include_str!("../assets/portraits.txt");
        let keys: Vec<&str> = index.lines().skip(1).filter(|line| !line.trim().is_empty()).collect();
        let landing = include_str!("../index.html");
        let rows = format!(".units {{ --rows: {};", keys.len().div_ceil(12) - 1);
        assert!(landing.contains(&rows), "the portrait sheet has {} rows: index.html should say \"{rows}\"", keys.len().div_ceil(12));
        let mut shown = 0;
        for link in landing.split("<a href=\"units/#").skip(1) {
            let key = link.split('"').next().unwrap();
            let Some(style) = link.split('>').next().unwrap().split("style=\"").nth(1) else { continue };
            let at = keys.iter().position(|unit| unit.trim() == key).unwrap_or_else(|| panic!("{key} has a portrait"));
            assert_eq!(style.trim_end_matches('"'), format!("--i-col: {}; --i-row: {}", at % 12, at / 12), "{key}'s portrait");
            shown += 1;
        }
        assert_eq!(shown, 8);
    }

    #[test]
    fn pages_moved_into_a_folder_link_back_up() {
        let page = "<a href=\"./\">x</a><a href=\"?scenario=a&amp;fog=on\">y</a><a href=\"?units#tank\">z</a> url(\"portraits.png\") url(\"portraits-directorate.png\") \"?scenario=\" + id '?scenario=' + id";
        let moved = into_folder(page);
        assert_eq!(moved, "<a href=\"../\">x</a><a href=\"../?scenario=a&amp;fog=on\">y</a><a href=\"../units/#tank\">z</a> url(\"../portraits.png\") url(\"../portraits-directorate.png\") \"../?scenario=\" + id '../?scenario=' + id");
    }

    #[test]
    fn the_real_pages_moved_into_folders_start_the_game_from_the_site_root() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        for page in [crate::unit_database::page(&db), crate::scenario_page::page(&crate::sim::playtest_scenarios::all(), &db)] {
            let moved = into_folder(&page);
            for stray in ["href=\"?", "\"?scenario=", "'?scenario=", "url(\"portraits", "href=\"./", "=\"thumbnail.png", "=\"site.css"] {
                assert!(!moved.contains(stray), "a moved page still links {stray}");
            }
        }
    }
}
