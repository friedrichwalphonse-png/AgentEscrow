use agentescrow::{AgentEscrow, AgentEscrowClient, Error, MilestoneStatus};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::token::{Client as TokenClient, StellarAssetClient};
use soroban_sdk::{Address, BytesN, Env, String, Vec};

fn setup(env: &Env) -> (Address, TokenClient) {
    env.mock_all_auths();
    let admin = Address::generate(env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token_address = sac.address();
    let client = TokenClient::new(env, &token_address);
    (token_address, client)
}

#[test]
fn full_happy_path() {
    let env = Env::default();
    let (token, tok) = setup(&env);
    let payer = Address::generate(&env);
    let agent = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &1000);

    let amounts = Vec::from_array(&env, [10_i128, 10, 10]);
    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);

    let job_id = client
        .create_escrow(
            &payer,
            &agent,
            &arbiter,
            &token,
            &amounts,
            &String::from_str(&env, "scout-bot"),
        )
        ;
    assert_eq!(job_id, 0);

    client.fund(&job_id);
    assert_eq!(tok.balance(&contract_id), 30);
    assert_eq!(tok.balance(&payer), 970);

    client.accept(&job_id);

    let hash = BytesN::from_array(&env, &[1u8; 32]);
    client.submit(&job_id, &0, &hash);
    let ms = client.get_milestone(&job_id, &0);
    assert_eq!(ms.status, MilestoneStatus::Submitted);
    assert_eq!(ms.result_hash, hash);

    client.approve(&job_id, &0);
    let ms = client.get_milestone(&job_id, &0);
    assert_eq!(ms.status, MilestoneStatus::Released);
    assert_eq!(tok.balance(&agent), 10);
    assert_eq!(tok.balance(&contract_id), 20);
}

#[test]
fn dispute_resolve_both_branches() {
    let env = Env::default();
    let (token, tok) = setup(&env);
    let payer = Address::generate(&env);
    let agent = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &1000);

    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);
    let job_id = client
        .create_escrow(
            &payer,
            &agent,
            &arbiter,
            &token,
            &Vec::from_array(&env, [10_i128, 10]),
            &String::from_str(&env, "bot"),
        )
        ;
    client.fund(&job_id);
    client.accept(&job_id);

    // ms0: agent submits, payer disputes, arbiter pays agent
    client.submit(&job_id, &0, &BytesN::from_array(&env, &[2u8; 32]));
    client.dispute(&job_id, &0, &payer);
    assert_eq!(
        client.get_milestone(&job_id, &0).status,
        MilestoneStatus::Disputed
    );
    client.resolve(&job_id, &0, &true);
    assert_eq!(tok.balance(&agent), 10);
    assert_eq!(
        client.get_milestone(&job_id, &0).status,
        MilestoneStatus::Released
    );

    // ms1: dispute pending, arbiter refunds payer
    client.dispute(&job_id, &1, &agent);
    client.resolve(&job_id, &1, &false);
    assert_eq!(
        client.get_milestone(&job_id, &1).status,
        MilestoneStatus::Refunded
    );
    assert_eq!(tok.balance(&payer), 990);
    assert_eq!(tok.balance(&contract_id), 0);
}

#[test]
fn cancel_before_accept_refunds() {
    let env = Env::default();
    let (token, tok) = setup(&env);
    let payer = Address::generate(&env);
    let agent = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &100);

    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);
    let job_id = client
        .create_escrow(
            &payer,
            &agent,
            &arbiter,
            &token,
            &Vec::from_array(&env, [25_i128]),
            &String::from_str(&env, "bot"),
        )
        ;
    client.fund(&job_id);
    client.cancel(&job_id);
    assert_eq!(tok.balance(&payer), 100);
    assert_eq!(tok.balance(&contract_id), 0);
}

#[test]
fn reputation_accumulates() {
    let env = Env::default();
    let (token, tok) = setup(&env);
    let payer = Address::generate(&env);
    let agent = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &1000);

    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);

    assert_eq!(client.get_reputation(&agent), (0u64, 0u64));

    for score in [5u32, 4] {
        let job_id = client
            .create_escrow(
                &payer,
                &agent,
                &arbiter,
                &token,
                &Vec::from_array(&env, [5_i128]),
                &String::from_str(&env, "bot"),
            );
        client.fund(&job_id);
        client.accept(&job_id);
        client.submit(&job_id, &0, &BytesN::from_array(&env, &[9u8; 32]));
        client.approve(&job_id, &0);
        client.rate_agent(&job_id, &score);
    }
    // avg of 5 and 4 = 4.5 -> 450
    assert_eq!(client.get_reputation(&agent), (2u64, 450u64));
}

#[test]
fn error_paths() {
    let env = Env::default();
    let (token, tok) = setup(&env);
    let payer = Address::generate(&env);
    let agent = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&payer, &1000);

    let contract_id = env.register(AgentEscrow, ());
    let client = AgentEscrowClient::new(&env, &contract_id);

    // invalid amounts
    assert_eq!(
        client
            .try_create_escrow(
                &payer,
                &agent,
                &arbiter,
                &token,
                &Vec::new(&env),
                &String::from_str(&env, "bot")
            )
            .unwrap_err(),
        Ok(Error::InvalidAmount)
    );
    assert_eq!(
        client
            .try_create_escrow(
                &payer,
                &agent,
                &arbiter,
                &token,
                &Vec::from_array(&env, [0_i128]),
                &String::from_str(&env, "bot")
            )
            .unwrap_err(),
        Ok(Error::InvalidAmount)
    );

    // not found
    assert_eq!(client.try_fund(&99).unwrap_err(), Ok(Error::NotFound));

    // accept before funded
    let job_id = client
        .create_escrow(
            &payer,
            &agent,
            &arbiter,
            &token,
            &Vec::from_array(&env, [10_i128]),
            &String::from_str(&env, "bot"),
        )
        ;
    assert_eq!(
        client.try_accept(&job_id).unwrap_err(),
        Ok(Error::NotFunded)
    );

    client.fund(&job_id);
    // double fund
    assert_eq!(
        client.try_fund(&job_id).unwrap_err(),
        Ok(Error::WrongStatus)
    );
    client.accept(&job_id);
    // double accept
    assert_eq!(
        client.try_accept(&job_id).unwrap_err(),
        Ok(Error::AlreadyAccepted)
    );

    // approve before submit -> WrongStatus
    assert_eq!(
        client.try_approve(&job_id, &0).unwrap_err(),
        Ok(Error::WrongStatus)
    );

    client.submit(&job_id, &0, &BytesN::from_array(&env, &[3u8; 32]));
    // double submit
    assert_eq!(
        client
            .try_submit(&job_id, &0, &BytesN::from_array(&env, &[4u8; 32]))
            .unwrap_err(),
        Ok(Error::WrongStatus)
    );
    // invalid milestone index
    assert_eq!(
        client
            .try_submit(&job_id, &5, &BytesN::from_array(&env, &[4u8; 32]))
            .unwrap_err(),
        Ok(Error::InvalidMilestone)
    );

    client.approve(&job_id, &0);
    // dispute after release
    assert_eq!(
        client.try_dispute(&job_id, &0, &payer).unwrap_err(),
        Ok(Error::WrongStatus)
    );

    // rating errors
    assert_eq!(
        client.try_rate_agent(&job_id, &0).unwrap_err(),
        Ok(Error::InvalidRating)
    );
    assert_eq!(
        client.try_rate_agent(&job_id, &6).unwrap_err(),
        Ok(Error::InvalidRating)
    );
    client.rate_agent(&job_id, &5);
    assert_eq!(
        client.try_rate_agent(&job_id, &5).unwrap_err(),
        Ok(Error::AlreadyRated)
    );
    assert_eq!(client.get_reputation(&agent), (1u64, 500u64));
}
