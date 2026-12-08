#![forbid(unsafe_code)]
//! sigmaos-adium — instant-messaging service CLI.
//!
//! Usage:
//!   sigmaos-adium [--store f] account add <id> <name> <protocol> <user> [server] [port] |
//!                 account connect|disconnect|list|get <id>
//!   sigmaos-adium [--store f] contact add <id> <name> <protocol> |
//!                 contact list|online|search <q>|get <id>|
//!                 contact status <id> <status>|block|unblock <id>
//!   sigmaos-adium [--store f] conv create <direct|group|channel|chatroom> <name> <p1,p2,...> |
//!                 conv list | conv messages <conv-id>
//!   sigmaos-adium [--store f] send <from-id> <to-id> <text...> |
//!                 msg read|delivered <msg-id> | msg list
//!   sigmaos-adium [--store f] stats
//!
//! Protocols: xmpp|irc|aim|icq|yahoo|msn|googletalk|facebook|whatsapp|
//! telegram|signal|matrix|custom:<name>
//! Statuses: online|away|busy|invisible|offline|dnd
//! Store: --store > $SIGMAOS_IM_STORE > XDG state sigmaos-adium/im.json.

use adium::{
    ChatAccount, ChatContact, ChatProtocol, ContactStatus, ConversationType,
    InstantMessagingService, MessageType,
};
use std::path::PathBuf;
use std::process::ExitCode;

fn store_path(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--store") {
        if let Some(p) = args.get(i + 1) {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("SIGMAOS_IM_STORE") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|_| PathBuf::from("/tmp"));
    base.join("sigmaos-adium").join("im.json")
}

fn strip_store(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a == "--store" {
            skip = true;
            continue;
        }
        out.push(a.clone());
    }
    out
}

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-adium: {msg}");
    ExitCode::FAILURE
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-adium [--store f] account|contact|conv|send|msg|stats");
    std::process::exit(2);
}

fn parse_protocol(s: &str) -> Option<ChatProtocol> {
    Some(match s.to_ascii_lowercase().as_str() {
        "xmpp" => ChatProtocol::XMPP,
        "irc" => ChatProtocol::IRC,
        "aim" => ChatProtocol::AIM,
        "icq" => ChatProtocol::ICQ,
        "yahoo" => ChatProtocol::Yahoo,
        "msn" => ChatProtocol::MSN,
        "googletalk" => ChatProtocol::GoogleTalk,
        "facebook" => ChatProtocol::Facebook,
        "whatsapp" => ChatProtocol::WhatsApp,
        "telegram" => ChatProtocol::Telegram,
        "signal" => ChatProtocol::Signal,
        "matrix" => ChatProtocol::Matrix,
        other => {
            if let Some(name) = other.strip_prefix("custom:") {
                ChatProtocol::Custom(name.to_string())
            } else {
                ChatProtocol::Custom(other.to_string())
            }
        }
    })
}

fn parse_status(s: &str) -> Option<ContactStatus> {
    Some(match s.to_ascii_lowercase().as_str() {
        "online" => ContactStatus::Online,
        "away" => ContactStatus::Away,
        "busy" => ContactStatus::Busy,
        "invisible" => ContactStatus::Invisible,
        "offline" => ContactStatus::Offline,
        "dnd" | "donotdisturb" => ContactStatus::DoNotDisturb,
        _ => return None,
    })
}

fn parse_conv_type(s: &str) -> Option<ConversationType> {
    Some(match s.to_ascii_lowercase().as_str() {
        "direct" | "dm" => ConversationType::Direct,
        "group" => ConversationType::Group,
        "channel" => ConversationType::Channel,
        "chatroom" | "chat-room" => ConversationType::ChatRoom,
        _ => return None,
    })
}

fn save(s: &InstantMessagingService, path: &std::path::Path) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    s.save_to(path).map_err(|e| format!("save: {e}"))
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let path = store_path(&raw);
    let args = strip_store(&raw);
    let Some(cmd) = args.first() else { usage() };
    let rest = &args[1..];

    let mut svc = InstantMessagingService::new();
    if let Err(e) = svc.load_from(&path) {
        return fail(format!("load {}: {e}", path.display()));
    }

    let mut dirty = true;
    let result: Result<(), String> = match cmd.as_str() {
        "account" => match rest.first().map(String::as_str) {
            Some("add") => {
                let (Some(id), Some(name), Some(proto), Some(user)) =
                    (rest.get(1), rest.get(2), rest.get(3), rest.get(4))
                else {
                    usage()
                };
                let Some(protocol) = parse_protocol(proto) else {
                    return fail("bad protocol");
                };
                let server = rest.get(5).cloned().unwrap_or_default();
                let port = rest.get(6).and_then(|p| p.parse().ok()).unwrap_or(0);
                let acct = ChatAccount {
                    id: id.clone(),
                    account_name: name.clone(),
                    protocol,
                    username: user.clone(),
                    password: String::new(),
                    server,
                    port,
                    connected: false,
                    auto_connect: false,
                    status: ContactStatus::Offline,
                    status_message: String::new(),
                };
                svc.add_account(acct);
                println!("{id}");
                Ok(())
            }
            Some("connect") | Some("disconnect") => {
                let Some(id) = rest.get(1) else { usage() };
                let ok = if rest[0] == "connect" {
                    svc.connect_account(id)
                } else {
                    svc.disconnect_account(id)
                };
                if ok {
                    println!("{} {id}", rest[0]);
                    Ok(())
                } else {
                    Err(format!("account '{id}' not found"))
                }
            }
            Some("list") => {
                for a in svc.get_all_accounts() {
                    println!(
                        "{}\t{}\t{:?}\t{}@{}\tconnected={}",
                        a.id, a.account_name, a.protocol, a.username, a.server, a.connected
                    );
                }
                dirty = false;
                Ok(())
            }
            Some("get") => {
                let Some(id) = rest.get(1) else { usage() };
                match svc.get_account(id) {
                    Some(a) => {
                        println!("id: {}", a.id);
                        println!("name: {}", a.account_name);
                        println!("protocol: {:?}", a.protocol);
                        println!("username: {}", a.username);
                        println!("server: {}:{}", a.server, a.port);
                        println!("connected: {}", a.connected);
                        dirty = false;
                        Ok(())
                    }
                    None => Err(format!("account '{id}' not found")),
                }
            }
            _ => usage(),
        },
        "contact" => match rest.first().map(String::as_str) {
            Some("add") => {
                let (Some(id), Some(name), Some(proto)) = (rest.get(1), rest.get(2), rest.get(3))
                else {
                    usage()
                };
                let Some(protocol) = parse_protocol(proto) else {
                    return fail("bad protocol");
                };
                let c = ChatContact {
                    id: id.clone(),
                    name: name.clone(),
                    alias: String::new(),
                    protocol,
                    status: ContactStatus::Offline,
                    status_message: String::new(),
                    avatar_url: None,
                    last_seen: 0,
                    groups: vec![],
                    notes: String::new(),
                    blocked: false,
                };
                svc.add_contact(c);
                println!("{id}");
                Ok(())
            }
            Some("list") => {
                for c in svc.get_all_contacts() {
                    println!("{}\t{}\t{:?}\t{:?}", c.id, c.name, c.protocol, c.status);
                }
                dirty = false;
                Ok(())
            }
            Some("online") => {
                for c in svc.get_online_contacts() {
                    println!("{}\t{}", c.id, c.name);
                }
                dirty = false;
                Ok(())
            }
            Some("search") => {
                let Some(q) = rest.get(1) else { usage() };
                for c in svc.search_contacts(q) {
                    println!("{}\t{}\t{:?}", c.id, c.name, c.protocol);
                }
                dirty = false;
                Ok(())
            }
            Some("get") => {
                let Some(id) = rest.get(1) else { usage() };
                match svc.get_contact(id) {
                    Some(c) => {
                        println!("id: {}", c.id);
                        println!("name: {}", c.name);
                        println!("alias: {}", c.alias);
                        println!("protocol: {:?}", c.protocol);
                        println!("status: {:?}", c.status);
                        println!("blocked: {}", c.blocked);
                        dirty = false;
                        Ok(())
                    }
                    None => Err(format!("contact '{id}' not found")),
                }
            }
            Some("status") => {
                let (Some(id), Some(st)) = (rest.get(1), rest.get(2)) else {
                    usage()
                };
                let Some(status) = parse_status(st) else {
                    return fail("bad status (online|away|busy|invisible|offline|dnd)");
                };
                if svc.update_contact_status(id, status.clone(), String::new()) {
                    println!("{id}: {status:?}");
                    Ok(())
                } else {
                    Err(format!("contact '{id}' not found"))
                }
            }
            Some("block") | Some("unblock") => {
                let Some(id) = rest.get(1) else { usage() };
                let ok = if rest[0] == "block" {
                    svc.block_contact(id)
                } else {
                    svc.unblock_contact(id)
                };
                if ok {
                    println!("{} {id}", rest[0]);
                    Ok(())
                } else {
                    Err(format!("contact '{id}' not found"))
                }
            }
            _ => usage(),
        },
        "conv" => match rest.first().map(String::as_str) {
            Some("create") => {
                let (Some(ty), Some(name), Some(parts)) = (rest.get(1), rest.get(2), rest.get(3))
                else {
                    usage()
                };
                let Some(ct) = parse_conv_type(ty) else {
                    return fail("bad type (direct|group|channel|chatroom)");
                };
                let participants: Vec<String> =
                    parts.split(',').map(|s| s.trim().to_string()).collect();
                let id = svc.create_conversation(ct, participants, name.clone());
                println!("{id}");
                Ok(())
            }
            Some("list") => {
                for c in svc.get_all_conversations() {
                    println!(
                        "{}\t{:?}\t{}\tmsgs={}\tunread={}",
                        c.id,
                        c.conversation_type,
                        c.name,
                        c.messages.len(),
                        c.unread_count
                    );
                }
                dirty = false;
                Ok(())
            }
            Some("messages") => {
                let Some(id) = rest.get(1) else { usage() };
                match svc.get_conversation(id) {
                    Some(c) => {
                        for m in &c.messages {
                            println!(
                                "{}\t{} -> {}\t{}",
                                m.id, m.sender_id, m.recipient_id, m.content
                            );
                        }
                        dirty = false;
                        Ok(())
                    }
                    None => Err(format!("conversation '{id}' not found")),
                }
            }
            _ => usage(),
        },
        "send" => {
            let (Some(from), Some(to)) = (rest.first(), rest.get(1)) else {
                usage()
            };
            if rest.len() < 3 {
                usage();
            }
            let content = rest[2..].join(" ");
            let mid = svc.send_message(from, to, content, MessageType::Text);
            println!("{mid}");
            Ok(())
        }
        "msg" => match rest.first().map(String::as_str) {
            Some("read") | Some("delivered") => {
                let Some(id) = rest.get(1) else { usage() };
                let ok = if rest[0] == "read" {
                    svc.mark_message_read(id)
                } else {
                    svc.mark_message_delivered(id)
                };
                if ok {
                    println!("{} {id}", rest[0]);
                    Ok(())
                } else {
                    Err(format!("message '{id}' not found"))
                }
            }
            Some("list") => {
                for m in svc.get_all_messages() {
                    println!(
                        "{}\t{} -> {}\t{:?}\t{}",
                        m.id, m.sender_id, m.recipient_id, m.status, m.content
                    );
                }
                dirty = false;
                Ok(())
            }
            _ => usage(),
        },
        "stats" => {
            let s = svc.get_statistics();
            println!("accounts: {}", s.total_accounts);
            println!("contacts: {}", s.total_contacts);
            println!("online_contacts: {}", s.online_contacts);
            println!("conversations: {}", s.total_conversations);
            println!("messages: {}", s.total_messages);
            dirty = false;
            Ok(())
        }
        _ => usage(),
    };

    match result {
        Ok(()) => {
            if dirty {
                if let Err(e) = save(&svc, &path) {
                    return fail(e);
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
