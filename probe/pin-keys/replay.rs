
#[test]
fn kp_replay() {
    for seed in std::env::var("KP_SEEDS").unwrap().split(',') {
        println!("{}", differ(seed.parse().unwrap()));
    }
}
