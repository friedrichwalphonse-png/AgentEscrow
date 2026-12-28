#![no_std]
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, BytesN, Env, String, Vec,
};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MilestoneStatus {
    Pending,
    Submitted,
    Approved,
    Disputed,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Milestone {
    pub amount: i128,
    pub status: MilestoneStatus,
    pub result_hash: BytesN<32>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Job {
    pub payer: Address,
    pub agent: Address,
    pub arbiter: Address,
    pub token: Address,
    pub total: i128,
    pub milestones: Vec<Milestone>,
    pub accepted: bool,
    pub funded: bool,
    pub rated: bool,
    pub agent_id: String,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Error {
    NotFound = 1,
    NotAuthorized = 2,
    AlreadyAccepted = 3,
    NotFunded = 4,
    InvalidAmount = 5,
    InvalidMilestone = 6,
    WrongStatus = 7,
    InvalidRating = 8,
    AlreadyRated = 9,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
enum DataKey {
    Jobs,
    NextJob,
    Reputations,
}

#[contract]
pub struct AgentEscrow;

#[contractimpl]
impl AgentEscrow {
    /// Create a new escrow job. Returns the job_id. Payer is the caller.
    pub fn create_escrow(
        env: Env,
        payer: Address,
        agent: Address,
        arbiter: Address,
        token: Address,
        amounts: Vec<i128>,
        agent_id: String,
    ) -> Result<u64, Error> {
        payer.require_auth();
        let n = amounts.len();
        if n == 0 {
            return Err(Error::InvalidAmount);
        }
        let mut total: i128 = 0;
        let mut milestones = Vec::new(&env);
        for i in 0..n {
            let amount = amounts.get(i).unwrap();
            if amount <= 0 {
                return Err(Error::InvalidAmount);
            }
            total += amount;
            milestones.push_back(Milestone {
                amount,
                status: MilestoneStatus::Pending,
                result_hash: BytesN::from_array(&env, &[0u8; 32]),
            });
        }
        let job_id = env.storage().instance().get(&DataKey::NextJob).unwrap_or(0u64);
        env.storage()
            .instance()
            .set(&DataKey::NextJob, &(job_id + 1));
        let job = Job {
            payer,
            agent,
            arbiter,
            token,
            total,
            milestones,
            accepted: false,
            funded: false,
            rated: false,
            agent_id,
        };
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("created", total));
        Ok(job_id)
    }

    /// Payer funds the escrow: transfers the total into the contract.
    pub fn fund(env: Env, job_id: u64) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if job.funded {
            return Err(Error::WrongStatus);
        }
        job.payer.require_auth();
        let client = token::Client::new(&env, &job.token);
        client.transfer(&job.payer, &env.current_contract_address(), &job.total);
        job.funded = true;
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("funded", job.total));
        Ok(())
    }

    /// Agent accepts the funded job.
    pub fn accept(env: Env, job_id: u64) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if !job.funded {
            return Err(Error::NotFunded);
        }
        if job.accepted {
            return Err(Error::AlreadyAccepted);
        }
        job.agent.require_auth();
        job.accepted = true;
        Self::store_job(&env, job_id, &job);
        env.events().publish(("escrow", job_id), ("accepted",));
        Ok(())
    }

    /// Agent submits milestone result (hash of the work product).
    pub fn submit(env: Env, job_id: u64, ms_index: u32, result_hash: BytesN<32>) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if !job.accepted {
            return Err(Error::WrongStatus);
        }
        job.agent.require_auth();
        let mut ms = Self::get_milestone(&env, job_id, ms_index)?;
        if ms.status != MilestoneStatus::Pending {
            return Err(Error::WrongStatus);
        }
        ms.status = MilestoneStatus::Submitted;
        ms.result_hash = result_hash;
        job.milestones.set(ms_index, ms);
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("submitted", ms_index));
        Ok(())
    }

    /// Payer approves a submitted milestone: pays the agent.
    pub fn approve(env: Env, job_id: u64, ms_index: u32) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if !job.funded || !job.accepted {
            return Err(Error::WrongStatus);
        }
        job.payer.require_auth();
        let mut ms = Self::get_milestone(&env, job_id, ms_index)?;
        if ms.status != MilestoneStatus::Submitted {
            return Err(Error::WrongStatus);
        }
        let client = token::Client::new(&env, &job.token);
        client.transfer(&env.current_contract_address(), &job.agent, &ms.amount);
        ms.status = MilestoneStatus::Released;
        job.milestones.set(ms_index, ms);
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("approved", ms_index));
        Ok(())
    }

    /// Payer or agent (`by`) disputes a milestone (Pending or Submitted).
    pub fn dispute(env: Env, job_id: u64, ms_index: u32, by: Address) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if !job.funded {
            return Err(Error::NotFunded);
        }
        if by != job.payer && by != job.agent {
            return Err(Error::NotAuthorized);
        }
        by.require_auth();
        let mut ms = Self::get_milestone(&env, job_id, ms_index)?;
        if ms.status != MilestoneStatus::Pending && ms.status != MilestoneStatus::Submitted {
            return Err(Error::WrongStatus);
        }
        ms.status = MilestoneStatus::Disputed;
        job.milestones.set(ms_index, ms);
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("disputed", ms_index));
        Ok(())
    }

    /// Arbiter resolves a disputed milestone.
    pub fn resolve(env: Env, job_id: u64, ms_index: u32, pay_agent: bool) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        job.arbiter.require_auth();
        let mut ms = Self::get_milestone(&env, job_id, ms_index)?;
        if ms.status != MilestoneStatus::Disputed {
            return Err(Error::WrongStatus);
        }
        let client = token::Client::new(&env, &job.token);
        if pay_agent {
            client.transfer(&env.current_contract_address(), &job.agent, &ms.amount);
            ms.status = MilestoneStatus::Released;
        } else {
            client.transfer(&env.current_contract_address(), &job.payer, &ms.amount);
            ms.status = MilestoneStatus::Refunded;
        }
        job.milestones.set(ms_index, ms);
        Self::store_job(&env, job_id, &job);
        env.events().publish(
            ("escrow", job_id),
            ("resolved", ms_index, pay_agent),
        );
        Ok(())
    }

    /// Payer cancels before the agent accepted: refunds the total.
    pub fn cancel(env: Env, job_id: u64) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        if !job.funded {
            return Err(Error::NotFunded);
        }
        if job.accepted {
            return Err(Error::WrongStatus);
        }
        job.payer.require_auth();
        for i in 0..job.milestones.len() {
            let mut ms = job.milestones.get(i).unwrap();
            if ms.status != MilestoneStatus::Pending {
                return Err(Error::WrongStatus);
            }
            ms.status = MilestoneStatus::Refunded;
            job.milestones.set(i, ms);
        }
        let client = token::Client::new(&env, &job.token);
        client.transfer(&env.current_contract_address(), &job.payer, &job.total);
        Self::store_job(&env, job_id, &job);
        env.events()
            .publish(("escrow", job_id), ("cancelled", job.total));
        Ok(())
    }

    /// Payer rates the agent once per job (1..=5).
    pub fn rate_agent(env: Env, job_id: u64, score: u32) -> Result<(), Error> {
        let mut job = Self::get_job(&env, job_id)?;
        job.payer.require_auth();
        if score < 1 || score > 5 {
            return Err(Error::InvalidRating);
        }
        if job.rated {
            return Err(Error::AlreadyRated);
        }
        job.rated = true;
        Self::store_job(&env, job_id, &job);
        let mut reps = env
            .storage()
            .instance()
            .get::<DataKey, soroban_sdk::Map<Address, (u64, u64)>>(&DataKey::Reputations)
            .unwrap_or_else(|| soroban_sdk::Map::new(&env));
        let mut rep = reps.get(job.agent.clone()).unwrap_or((0u64, 0u64));
        rep.0 += 1;
        rep.1 += score as u64;
        reps.set(job.agent.clone(), rep);
        env.storage().instance().set(&DataKey::Reputations, &reps);
        env.events()
            .publish(("reputation", job.agent.clone()), (rep.0, rep.1));
        Ok(())
    }

    /// Returns (n_jobs_rated, avg_score_x100).
    pub fn get_reputation(env: Env, agent: Address) -> (u64, u64) {
        let reps = env
            .storage()
            .instance()
            .get::<DataKey, soroban_sdk::Map<Address, (u64, u64)>>(&DataKey::Reputations)
            .unwrap_or_else(|| soroban_sdk::Map::new(&env));
        let rep = reps.get(agent).unwrap_or((0u64, 0u64));
        if rep.0 == 0 {
            return (0, 0);
        }
        (rep.0, (rep.1 * 100) / rep.0)
    }

pub fn get_job(env: &Env, job_id: u64) -> Result<Job, Error> {
        let jobs = env
            .storage()
            .instance()
            .get::<DataKey, soroban_sdk::Map<u64, Job>>(&DataKey::Jobs)
            .unwrap_or_else(|| soroban_sdk::Map::new(&env));
        jobs.get(job_id).ok_or(Error::NotFound)
    }

    pub fn get_milestone(env: &Env, job_id: u64, ms_index: u32) -> Result<Milestone, Error> {
        let job = Self::get_job(&env, job_id)?;
        job.milestones.get(ms_index).ok_or(Error::InvalidMilestone)
    }

    fn store_job(env: &Env, job_id: u64, job: &Job) {
        let mut jobs = env
            .storage()
            .instance()
            .get::<DataKey, soroban_sdk::Map<u64, Job>>(&DataKey::Jobs)
            .unwrap_or_else(|| soroban_sdk::Map::new(env));
        jobs.set(job_id, job.clone());
        env.storage().instance().set(&DataKey::Jobs, &jobs);
    }
}

