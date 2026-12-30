use quick_xml::{Reader,events::Event};
use std::fmt::Write;

#[derive(Clone,Debug,Default,Eq,PartialEq)]
pub enum Style { #[default] Body, Heading, Subheading, Code, Quote, Caption }

#[derive(Default,Debug,PartialEq)]
pub struct Block { pub style:Style, pub text:String }

pub const MAX_BYTES:u64=2*1024*1024;

pub fn document(html:&str)->Option<Vec<Block>> {
    if html.len()>MAX_BYTES as usize {return None}
    let mut reader=Reader::from_str(html.trim_start_matches('\u{feff}'));
    reader.config_mut().check_end_names=false;
    reader.config_mut().allow_unmatched_ends=true;
    let mut hidden:Option<String>=None;
    let mut block=Block::default();
    let mut lists:Vec<Option<usize>>=Vec::new();
    let mut blocks=Vec::new();
    let flush=|block:&mut Block,blocks:&mut Vec<Block>| {
        let mut b=std::mem::take(block);
        if b.style!=Style::Code { b.text=b.text.split_whitespace().collect::<Vec<_>>().join(" "); }
        if !b.text.trim().is_empty(){blocks.push(b)}
    };
    while blocks.len()<4096 {
        let event=reader.read_event().ok()?;
        let closing=matches!(event,Event::End(_));
        let empty=matches!(event,Event::Empty(_));
        let mut alt=None;
        let name=match event {
            Event::Start(tag)|Event::Empty(tag)=>{
                let name=String::from_utf8_lossy(tag.local_name().as_ref()).to_ascii_lowercase();
                if name=="img" && hidden.is_none() {
                    alt=tag.try_get_attribute("alt").ok().flatten()
                        .and_then(|a|a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|s|s.into_owned()))
                        .filter(|s|!s.trim().is_empty());
                }
                name
            }
            Event::End(tag)=>String::from_utf8_lossy(tag.local_name().as_ref()).to_ascii_lowercase(),
            Event::Eof=>break,
            _ if hidden.is_some()=>continue,
            Event::Text(t)=>{block.text.push_str(&t.decode().ok()?);continue}
            Event::GeneralRef(t)=>{
                let entity=t.decode().ok()?;
                match entity.as_ref() {
                    "nbsp"=>block.text.push(' '), "mdash"=>block.text.push('—'), "copy"=>block.text.push('©'),
                    s=>{
                        let raw=format!("&{s};");
                        block.text.push_str(&quick_xml::escape::unescape(&raw).unwrap_or_else(|_|raw.as_str().into()));
                    }
                }
                continue
            }
            _=>continue
        };
        if let Some(hide)=&hidden {
            if closing && *hide==name {hidden=None}
            continue
        }
        match name.as_str() {
            "head"|"script"|"style"|"object"|"iframe"|"svg"|"template"|"noscript" if !closing && !empty=>hidden=Some(name),
            "ol"|"ul"=>{
                flush(&mut block,&mut blocks);
                if closing {lists.pop();}
                else if !empty {lists.push((name=="ol").then_some(1));}
            }
            "img" if !closing=>{
                if let Some(attr)=alt {block.text.push_str(&format!(" [{attr}] "));}
            }
            "p"|"h1"|"h2"|"h3"|"h4"|"h5"|"h6"|"div"|"br"|"main"|"article"|"section"|"li"|"tr"|"pre"|"hr"|"blockquote"|"figcaption"|"caption"|"dt"|"dd"|"address"|"summary"|"header"|"footer"=>{
                flush(&mut block,&mut blocks);
                if !closing {
                    match name.as_str() {
                        "h1"=>block.style=Style::Heading,
                        "h2"|"h3"|"h4"|"h5"|"h6"=>block.style=Style::Subheading,
                        "pre"=>block.style=Style::Code,
                        "blockquote"|"address"=>block.style=Style::Quote,
                        "figcaption"|"caption"|"dt"|"summary"=>block.style=Style::Caption,
                        "li"=>if let Some(Some(n))=lists.last_mut() {
                            let _=write!(block.text,"{n}. ");
                            *n+=1;
                        } else {block.text.push_str("• ");},
                        _=>{}
                    }
                }
            }
            "td"|"th" if !closing && !block.text.trim().is_empty()=>block.text.push_str("  │  "),
            _=>{}
        }
    }
    flush(&mut block,&mut blocks);
    Some(blocks)
}

#[test]
fn local_view_has_no_active_content() {
    let blocks=document(r#"<!doctype html><head><style>hidden</style></head><h1>Win &amp; Rust</h1>
    <P>Hi <b>there</b><br>ok</P><script>fetch('url')</script><iframe src="a">hidden</iframe><li>item</li>"#).unwrap();
    assert_eq!(blocks[0].style,Style::Heading);
    assert_eq!(blocks.iter().map(|b|b.text.as_str()).collect::<Vec<_>>(),["Win & Rust","Hi there","ok","• item"]);
    assert!(document(&"x".repeat(MAX_BYTES as usize+1)).is_none());
}

#[test]
fn offline_reader_retains_structure_without_fetching_images() {
    let blocks=document(r#"<ol><li>One</li><li>Two</li></ol><blockquote>Note</blockquote><img alt="Example" src="x"><tr><td>A</td><td>B</td></tr>"#).unwrap();
    assert_eq!(blocks[2].style,Style::Quote);
    assert_eq!(blocks.iter().map(|b|b.text.as_str()).collect::<Vec<_>>(),["1. One","2. Two","Note","[Example]","A │ B"]);
}
