//! What the notes window works with and what needs no window: Markdown text that is shown without its marks (`lines`, `inline`,
//! `shown`), changing it (`doc`), notebooks as folders of `.md` files (`store`), and HTML (`html`).
pub mod doc;
pub mod find;
pub mod html;
pub mod inline;
pub mod lines;
pub mod links;
pub mod shown;
pub mod store;
pub mod table;
