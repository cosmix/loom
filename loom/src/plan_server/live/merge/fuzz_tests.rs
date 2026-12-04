use super::tests::{apply, contents, full_state, insert, peer};
use super::{merge_disk, Base};
use std::collections::{BTreeSet, VecDeque};
use std::fmt::Write;
use std::time::Instant;
use yrs::{Doc, ReadTxn, Text, Transact};

const TYPISTS: usize = 10;
const ROUNDS: usize = 20;
const WIDTH: usize = 5; // Each token is one ASCII line, e.g. "c037\n".

struct Xorshift(u64);

impl Xorshift {
    fn index(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

struct Network {
    docs: Vec<Doc>,
    links: Vec<Link>,
}

struct Link {
    sender: usize,
    receiver: usize,
    queue: VecDeque<Vec<u8>>,
}

impl Network {
    fn new(initial: &str) -> Self {
        let docs: Vec<_> = (0..=TYPISTS).map(|id| peer(1 + id as u64)).collect();
        let initial = insert(&docs[0], 0, initial);
        for client in &docs[1..] {
            apply(client, &initial);
        }
        let mut links = Vec::new();
        for client in 1..=TYPISTS {
            for (sender, receiver) in [(client, 0), (0, client)] {
                links.push(Link {
                    sender,
                    receiver,
                    queue: VecDeque::new(),
                });
            }
        }
        Self { docs, links }
    }

    fn send(&mut self, sender: usize, except: Option<usize>, update: &[u8]) {
        for link in &mut self.links {
            if link.sender == sender && Some(link.receiver) != except {
                link.queue.push_back(update.to_vec());
            }
        }
    }

    fn deliver(&mut self, rng: &mut Xorshift, count: usize) {
        for _ in 0..count {
            let mut ready: Vec<_> = self
                .links
                .iter_mut()
                .filter(|l| !l.queue.is_empty())
                .collect();
            if ready.is_empty() {
                break;
            }
            let index = rng.index(ready.len());
            let link = ready.swap_remove(index);
            let update = link.queue.pop_front().unwrap();
            let sender = link.sender;
            apply(&self.docs[link.receiver], &update);
            if link.receiver == 0 {
                assert!(!self.docs[0].transact().has_missing_updates());
                self.send(0, Some(sender), &update);
            }
        }
    }
}

struct Tokens {
    inserted: BTreeSet<String>,
    deleted: BTreeSet<String>,
}

impl Tokens {
    fn edit(&mut self, doc: &Doc, serial: usize, rng: &mut Xorshift) -> Vec<u8> {
        let visible = contents(doc);
        let count = visible.len() / WIDTH;
        if count > 0 && rng.index(4) == 0 {
            let start = WIDTH * rng.index(count);
            let line = &visible[start..start + WIDTH];
            assert!(self.inserted.contains(line), "unknown deletion {line:?}");
            self.deleted.insert(line.to_owned());
            let root = doc.get_or_insert_text("text");
            let mut txn = doc.transact_mut();
            root.remove_range(&mut txn, start as u32, WIDTH as u32);
            txn.encode_update_v1()
        } else {
            let line = format!("c{serial:03}\n");
            let start = WIDTH * rng.index(count + 1);
            self.inserted.insert(line.clone());
            insert(doc, start as u32, &line)
        }
    }

    fn check(&self, network: &Network, seed: u64) {
        let server = contents(&network.docs[0]);
        for (i, client) in network.docs.iter().enumerate().skip(1) {
            assert_eq!(contents(client), server, "seed {seed}, client {i}");
        }
        let mut actual: Vec<_> = server.split_inclusive('\n').collect();
        actual.sort_unstable();
        let expected: Vec<_> = self
            .inserted
            .difference(&self.deleted)
            .map(String::as_str)
            .collect();
        assert_eq!(actual, expected, "seed {seed}");
        assert!(
            !self.deleted.is_empty(),
            "seed {seed} never deleted a token"
        );
    }
}

fn simulate(seed: u64) {
    let mut rng = Xorshift(seed);
    let initial = "s000\n";
    let mut network = Network::new(initial);
    let mut tokens = Tokens {
        inserted: BTreeSet::from([initial.to_owned()]),
        deleted: BTreeSet::new(),
    };
    for round in 0..ROUNDS {
        let base = Base::capture(&network.docs[0]);
        let mut disk = contents(&network.docs[0]);
        for i in 0..TYPISTS {
            let client = 1 + i;
            let update = tokens.edit(&network.docs[client], round * TYPISTS + i, &mut rng);
            network.send(client, None, &update);
            network.deliver(&mut rng, TYPISTS / 2);
        }

        let line = format!("d{round:03}\n");
        let offset = WIDTH * rng.index(disk.len() / WIDTH + 1);
        disk.insert_str(offset, &line);
        tokens.inserted.insert(line);
        let merged = merge_disk(&network.docs[0], &base, &disk, 100 + round as u64).unwrap();
        assert!(!network.docs[0].transact().has_missing_updates());
        network.send(0, None, &merged.update);
        network.deliver(&mut rng, TYPISTS * 4);
    }
    network.deliver(&mut rng, usize::MAX);
    tokens.check(&network, seed);
}

#[test]
fn test_converge_after_shuffled_client_and_disk_edits() {
    for seed in [0x78ac_d309, 0x11a5_beef, 0xcdf0_2307] {
        simulate(seed);
    }
}

#[test]
fn test_measure_merge_with_ten_typists_on_one_mib() {
    let mut disk = String::new();
    for row in 0..4096 {
        writeln!(disk, "{row:0255}").unwrap();
    }
    assert_eq!(disk.len(), 1 << 20);
    let network = Network::new(&disk);
    let server = &network.docs[0];
    let base = Base::capture(server);
    for (i, client) in network.docs[1..].iter().enumerate() {
        let update = insert(
            client,
            (256 * (i + 1) * 350) as u32,
            &format!("typist {i}\n"),
        );
        apply(server, &update);
    }

    disk.push_str("disk change\n");
    let start = Instant::now();
    merge_disk(server, &base, &disk, 100).unwrap();
    let elapsed = start.elapsed();
    let bytes = full_state(server).len();
    eprintln!("1 MiB disk merge with 10 typists: {elapsed:?}, encoded state: {bytes} bytes");
    let merged = contents(server);
    assert!(merged.ends_with("disk change\n"));
    for i in 0..TYPISTS {
        assert!(merged.contains(&format!("typist {i}\n")));
    }
}
