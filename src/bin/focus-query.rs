//! Long-running JSON Lines frontend for file lists. Uses the desktop query worker.
use focus::{
    efu,
    engine::{worker, Reply, Request},
    query::Query,
};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    path::Path,
    sync::mpsc,
};

fn output(out: &mut impl Write, data: &Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(data)?;
    bytes.push(b'\n');
    out.write_all(&bytes)?;
    out.flush()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: focus-query.exe FILE.efu < requests.jsonl")?;
    let db = efu::load(Path::new(&path))?;
    let (tx, rx) = mpsc::channel();
    let search = worker(db.clone(), move |msg| match msg {
        Reply::Page(data) => {
            let _ = tx.send(data);
        }
        Reply::Data(data) if data["type"] == "error" => {
            let _ = tx.send(data.to_string());
        }
        _ => (),
    });
    let mut out = io::stdout().lock();
    {
        let s = db.read().unwrap();
        output(
            &mut out,
            &json!({"type":"ready","records":s.count,"index_bytes":s.index_bytes(),
        "version":env!("CARGO_PKG_VERSION"),"accelerated":s.accelerated()}),
        )?;
    }
    for line in io::stdin().lock().lines() {
        let line = line?;
        let parsed = serde_json::from_str::<Query>(&line);
        match parsed {
            Ok(q) => {
                search.send(Request::Search(q))?;
                let mut data = rx.recv()?.into_bytes();
                data.push(b'\n');
                out.write_all(&data)?;
                out.flush()?;
            }
            Err(e) => output(&mut out, &json!({"type":"error","msg":e.to_string()}))?,
        }
    }
    Ok(())
}
