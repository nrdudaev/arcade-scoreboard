#[path = "../consts.rs"]
mod consts;
use crate::consts::*;

use tokio::{
    net::{TcpStream},
    io::{self, AsyncWriteExt, AsyncReadExt},
};
use std::{
    str::from_utf8,
    cmp::min,
};
use rand::RngExt;
use rand_distr::{Distribution, Normal};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    //let mut connection = TcpStream::connect("127.0.0.1:6380").await.expect("dog penis");
    let mut connection: TcpStream;
    match TcpStream::connect("127.0.0.1:8080").await {
        Ok(con) => connection = con,
        Err(_) => {
            let mut address = String::new();
            println!("Please enter server's address");
            loop {
                address.clear();
                std::io::stdin()
                    .read_line(&mut address)
                    .expect("failed to read line");
                address = address.trim().to_string();
                match TcpStream::connect(address.as_str()).await {
                    Ok(con) => {
                        connection = con;
                        break;
                    },
                    Err(_) => println!("Failed to connect, try again"),
                }

            }
        },
    }


    let task = tokio::spawn(async move {
        let mut stdout = io::stdout();
        println!("\n\nPlease enter your initials:\n");
        println!("(\"initials\" are three symbols consisting of letters and numbers)\n\n");
        player(connection).await;
    });

    task.await;
}

async fn player(mut connection: TcpStream) {
    let mut scoreboard: Vec<(String, u64)> = vec![];
    loop {
        let initials = initials_reader().await;
        let score = score_generator();

        let initials_and_score = serde_json::to_string(&(initials.clone(), score)).expect("serdenul v shtany");
        connection.write_all(initials_and_score.as_bytes()).await;

        let mut buf = [0; 4096];
        let n = connection.read(&mut buf).await.expect("failed to read from connection");
        let scb_str = String::from(from_utf8(&buf[0..n]).unwrap());
        let mut score_appendix: Vec<(String, u64)> = serde_json::from_str(&scb_str).expect("failed to deser");
        
        scoreboard_appender(&mut scoreboard, &mut score_appendix);
        
        scoreboard_printer(&scoreboard, &initials, score).await;
    }
}

async fn initials_reader() -> String {
    let mut initials = String::new();

    loop {
        let mut buf = [0; 64];
        let mut stdin = io::stdin();
        let mut stdout = io::stdout();
    
        let n = stdin.read(&mut buf).await.expect("failed to read from stdin");
        initials = from_utf8(&buf[0..n]).expect("failed to convert [u8] to string").trim().to_string();

        if initials.len() != 3 {
            initials.clear();
            stdout.write_all(b"Initials must be three symbols long, try again:").await;
            continue;
        } else if !letter_number(&initials) {
            initials.clear();
            stdout.write_all(b"Initials must consist of only letters and numbers, try again:").await;
            continue;
        } else {
            return initials;
        }
    }
}

fn letter_number(initials: &String) -> bool {
    for i in 0..initials.len() {
        let character = initials.as_bytes()[i as usize];
        if character > 122 || character < 48 || (character > 57 && character < 65) || (character > 90 && character < 97) {
            return false;
        }
    }

    true
}

fn score_generator() -> u64 {
    let mut rng = rand::rng();
    let mean: f64 = MAX_SCORE / 3.0;
    let std_distr = 240000.0;

    let normal = Normal::new(mean, std_distr).expect("failed to make a Normal");

    loop {
        let score = normal.sample(&mut rng);
        if score >= MIN_SCORE && score <= MAX_SCORE {
            return score.round() as u64;
        }
    }
}

fn scoreboard_appender(scoreboard: &mut Vec<(String, u64)>, mut appendix: &mut Vec<(String, u64)>) {
    appendix.sort_by_key(|k| k.1);
    if scoreboard.len() == 0 {
        scoreboard.append(&mut appendix);
        return;
    }

    let mut j = 0;
    while appendix.len() > 0 {
        while j < scoreboard.len() {
            if scoreboard[j].1 >= appendix[0].1 {
                scoreboard.insert(j, appendix[0].clone());
                appendix.remove(0);
                j += 1;
                break;
            } else if j == scoreboard.len() - 1 {
                scoreboard.append(&mut appendix);
                break;
            }
            j += 1;
        }
    }
}

async fn scoreboard_printer(scoreboard: &Vec<(String, u64)>, initials: &String, score: u64) {
    let mut stdout = io::stdout();
    let position = scoreboard.len() - scoreboard.iter().position(|entry| *entry == (initials.clone(), score)).expect("failed to get position");

    stdout.write_all(b"\n\n").await;
    let mut left_spaces = String::new();
    if position <= 15 {
        for i in 0..(min(15, scoreboard.len())) {
            formatting_space_generator(&mut left_spaces, i + 1, position);
            stdout.write_all(format!("{left_spaces}{}  {}    {}", i + 1, scoreboard[scoreboard.len() - i - 1].0, scoreboard[scoreboard.len() - i - 1].1).as_bytes()).await;
            if i + 1 == position {
                stdout.write_all(b" <-").await;
            }
            stdout.write_all(b"\n").await;
        }
        if scoreboard.len() > 15 {
            formatting_space_generator(&mut left_spaces, 0, position);
            stdout.write_all(format!("\n{left_spaces}     - - -\n").as_bytes()).await;
        }
    } else {
        for i in 0..10 {
            formatting_space_generator(&mut left_spaces, i + 1, position);
            stdout.write_all(format!("{left_spaces}{}  {}    {}\n", i + 1, scoreboard[scoreboard.len() - i - 1].0, scoreboard[scoreboard.len() - i - 1].1).as_bytes()).await;
        }
        formatting_space_generator(&mut left_spaces, 0, position);
        stdout.write_all(format!("\n{left_spaces}     - - -\n\n").as_bytes()).await;
        formatting_space_generator(&mut left_spaces, position, position);
        stdout.write_all(format!("{left_spaces}{position}  {initials}    {score}\n").as_bytes()).await;
        if scoreboard.len() > position {
            formatting_space_generator(&mut left_spaces, 0, position);
            stdout.write_all(format!("\n{left_spaces}     - - -\n").as_bytes()).await;
        }
    }
    stdout.write_all(b"\n\n").await;
}

fn formatting_space_generator(left_spaces: &mut String, number: usize, position: usize) {
    left_spaces.clear();
    let number_length = number.to_string().len();
    let position_length = position.to_string().len();

    left_spaces.push_str("  ");
    if position_length >= 2 {
        for _ in 0..=(position_length - number_length) {
            left_spaces.push_str(" ");
        }
    } else if number_length == 1 {
        left_spaces.push_str(" ");
    }
}