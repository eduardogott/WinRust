// name: Clipboard history
// author: Resolutefemi
// description: Keeps recent clipboard items searchable from Alt+Space
// permissions: clipboard, search

// WinRust keeps this mod's memory encrypted for your Windows account, and does not hand it what a password manager
// marks as private.

on clipboard(text) {
    if text == "" || text.len() > 20000 { return }
    let items = load("history", []);
    items = items.filter(|x| x != text);
    items.insert(0, text);
    let most = setting("items", 25);
    if items.len() > most { items.truncate(most) }
    save("history", items);
}

search q {
    let items = load("history", []);
    let ql = q.to_lower();
    let out = [];
    for item in items {
        if ql == "" || item.to_lower().contains(ql) {
            let preview = if item.len() > 60 { item.sub_string(0, 60) + "..." } else { item };
            out.push(#{ title: preview, subtitle: "Copy from clipboard history", copy: item });
        }
    }
    out
}

command "Clear clipboard history" {
    save("history", []);
    say("Clipboard history is empty now.")
}
