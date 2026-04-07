use tokio::{
    net::{TcpListener, TcpStream},
    io::{self, AsyncWriteExt, AsyncReadExt},
    sync::{
        mpsc,
        oneshot,
    },
};
use redis::{
    AsyncCommands,
    streams::StreamRangeReply,
};
use std::{
    str::from_utf8,
    collections::HashMap,
};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = TcpListener::bind("0.0.0.0:8080").await.expect("failed to bind");

    let (tx, mut rx) = mpsc::channel::<(String, mpsc::Sender<String>, u64)>(1024);

    let t_redis = tokio::spawn(async move {
        redis_scoreboard(rx).await;
    });

    let mut player_id: u64 = 0;
    loop {
        let (socket, _) = listener.accept().await.unwrap();
        let tx_clone = tx.clone();
        let player_id_clone = player_id;
        player_id += 1;
        tokio::spawn(async move {
            process(socket, tx_clone, player_id_clone).await;
        });
    }
    t_redis.await;
}

async fn process(mut socket: TcpStream, tx: mpsc::Sender<(String, mpsc::Sender<String>, u64)>, player_id: u64) {
    let mut buf = [0; 1024];
    let mut stdout = io::stdout();
    stdout.write_all(format!("player {} connected\n", player_id).as_bytes()).await;
    loop {
        let res = socket.read(&mut buf).await;
        let n = match res {
            Ok(n) => {
                if n == 0 {
                    stdout.write_all(format!("Player {player_id} left the game.\n").as_bytes()).await;
                    break;
                } else {
                    n
                }
            },
            Err(e) => {
                stdout.write_all(format!("Player {player_id} left the game.\n").as_bytes()).await;
                break;
            },
        };

        let entry = from_utf8(&buf[0..n]).unwrap().to_string();
        let (tx_scb, mut rx_scb) = mpsc::channel::<String>(1024);

        tx.send((entry, tx_scb, player_id)).await;

        let scoreboard: String = rx_scb.recv().await.expect("'None' from the '.recv()'");

        socket.write_all(scoreboard.as_bytes()).await.expect("failed to write to socket");
    }
}

async fn redis_scoreboard(mut rx: mpsc::Receiver<(String, mpsc::Sender<String>, u64)>) {
    let client = redis::Client::open("redis://127.0.0.1:6379/").unwrap();
    let mut redis_connection = client.get_multiplexed_async_connection().await.unwrap();
    let mut player_map: HashMap<u64/*player*/, u64/*last entry number*/> = HashMap::new();
    let mut current_entry_number: u64 = 1;
    let mut stdout = io::stdout();

    redis_connection.flushall::<()>().await;

    while let Some((entry, tx_scb, player_id)) = rx.recv().await {
        let (initials, score): (&str, u64) = serde_json::from_str(&entry).expect("failed to deser");
        stdout.write_all(format!("player {player_id}: {initials}  {score}\n").as_bytes()).await;

        redis_connection.xadd::<&str, u64, &str, u64, ()>(
            "scoreboard",
            current_entry_number,
            &[(initials, score)]
        ).await;

        let mut return_scoreboard: Vec<(String, u64)> = vec![];
        let mut range: StreamRangeReply;
        match player_map.insert(player_id, current_entry_number) {
            Some(last_entry) => range = redis_connection.xrange("scoreboard", last_entry + 1, "+").await.unwrap(),
            None => range = redis_connection.xrange("scoreboard", "-", "+").await.unwrap(),
        }
        current_entry_number += 1;

        for id in range.ids {
            for (initials, score) in id.map {
                return_scoreboard.push((redis::from_redis_value(redis::Value::SimpleString(initials)).expect("failed from_redis_value"), redis::from_redis_value(score).expect("failed from_redis_value")));
            }
        }

        let return_scoreboard_string = serde_json::to_string(&return_scoreboard).expect("failed to serialize Vec<(u64, String)>");

        tx_scb.send(return_scoreboard_string).await;
    }
}