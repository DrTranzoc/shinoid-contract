#[cfg(test)]
mod tests {
    use crate::msg::{
        ChestTypeConfig, ExecuteMsg, HuntDifficultyConfig, HuntDifficultySettingConfig, InstantiateMsg, MigrateMsg, QueryMsg, RewardConfig, TokenAttribute, UpdateMetadataOperation, UpdateStatePayload, UpdateTokenMetadataPayload
    };

    use cosmwasm_std::{ Addr, Empty, Uint128};
    use cw_multi_test::{App, Contract, ContractWrapper, Executor};
    fn mock_instantiate_msg() -> InstantiateMsg {
        InstantiateMsg {
            fee_collector: Some(Addr::unchecked("collector")),
            accepted_collections: vec!["collection1".to_string()],
            main_contract: "main_contract".to_string(),
            local_chain_prefix: "orai".to_string(),
            min_lockout_time: 100,
            inu_hunt_cooldown_time: 100,
            stuck_cooldown: 100,
            difficulty_setting: HuntDifficultyConfig {
                easy: HuntDifficultySettingConfig {
                    experience_points: 10,
                    trap_base_odds: 10,
                    max_bonus: 1,
                    max_steps: 5,
                    bonus_tokens: Uint128::new(1),
                    chest_reward: ChestTypeConfig {
                        chest_rarity: "rare".to_string(),
                        key_cost: Uint128::new(10),
                    },
                },
                medium: HuntDifficultySettingConfig {
                    experience_points: 20,
                    trap_base_odds: 20,
                    max_bonus: 2,
                    max_steps: 10,
                    bonus_tokens: Uint128::new(2),
                    chest_reward: ChestTypeConfig {
                        chest_rarity: "epic".to_string(),
                        key_cost: Uint128::new(20),
                    },
                },
                hard: HuntDifficultySettingConfig {
                    experience_points: 30,
                    trap_base_odds: 30,
                    max_bonus: 3,
                    max_steps: 15,
                    bonus_tokens: Uint128::new(3),
                    chest_reward: ChestTypeConfig {
                        chest_rarity: "legendary".to_string(),
                        key_cost: Uint128::new(30),
                    },
                },
            },
            rewards_list: vec![RewardConfig {
                target_chest: "rare".to_string(),
                reward_id: "reward1".to_string(),
                reward_type: "token".to_string(),
                odds: 100,
                denom: Some("orai".to_string()),
                token_amount: Some(Uint128::new(100)),
                consumable_amount: None,
                is_native: Some(true),
                item_catalog_id: None,
                consumable_name: None,
                nft_collection: None,
                nft_token_id: None,
            }],
            min_action_cooldown_time: 10,
            bonus_key_cooldown: 10,
            bonus_key_cost: Uint128::new(5),
        }
    }

    fn contract_shinoid() -> Box<dyn Contract<Empty>> {
        let contract = ContractWrapper::new(
            crate::contract::execute,
            crate::contract::instantiate,
            crate::contract::query,
        )
        .with_migrate(crate::contract::migrate);
        Box::new(contract)
    }

    #[test]
    fn test_instantiate_and_migrate() {
        let mut app = App::default();
        let code_id = app.store_code(contract_shinoid());

        let msg = mock_instantiate_msg();
        let contract_addr = app
            .instantiate_contract(
                code_id,
                Addr::unchecked("orai1cw9ap2sxk6yn7j4sgj0zj4qhr30f4pm223kvn5"),
                &msg,
                &[],
                "Shinoid",
                Some("orai1cw9ap2sxk6yn7j4sgj0zj4qhr30f4pm223kvn5".to_string()),
            )
            .unwrap();

        // Test migrate
        let migrate_msg = MigrateMsg {};
        app.migrate_contract(
            Addr::unchecked("orai1cw9ap2sxk6yn7j4sgj0zj4qhr30f4pm223kvn5"),
            contract_addr.clone(),
            &migrate_msg,
            code_id,
        )
        .unwrap();
    }

    #[test]
    fn test_update_state() {
        let mut app = App::default();
        let code_id = app.store_code(contract_shinoid());
        let contract_addr = app
            .instantiate_contract(
                code_id,
                Addr::unchecked("admin"),
                &mock_instantiate_msg(),
                &[],
                "Shinoid",
                None,
            )
            .unwrap();

        let update_msg = ExecuteMsg::UpdateState {
            state_changes: UpdateStatePayload {
                admin: Some(Addr::unchecked("new_admin")),
                fee_collector: None,
                main_contract: None,
                accepted_collections: None,
                min_lockout_time: None,
                inu_hunt_cooldown_time: None,
                stuck_cooldown: None,
                difficulty_setting: None,
                rewards_list: None,
                min_action_cooldown_time: None,
                bonus_key_cooldown: None,
                bonus_key_cost: None,
            },
        };
        app.execute_contract(
            Addr::unchecked("admin"),
            contract_addr.clone(),
            &update_msg,
            &[],
        )
        .unwrap();
    }

    #[test]
    fn test_update_metadata() {
        let mut app = App::default();
        let code_id = app.store_code(contract_shinoid());
        let contract_addr = app
            .instantiate_contract(
                code_id,
                Addr::unchecked("admin"),
                &mock_instantiate_msg(),
                &[],
                "Shinoid",
                None,
            )
            .unwrap();

        let update_metadata_msg = ExecuteMsg::UpdateMetadata {
            operation: UpdateMetadataOperation::Update {
                metadatas: vec![UpdateTokenMetadataPayload {
                    collection_archetype: "shinoid".to_string(),
                    collection_address: "collection1".to_string(),
                    token_id: "token1".to_string(),
                    name: "Shinoid #1".to_string(),
                    token_family: "neko".to_string(),
                    description: "A cool shinoid".to_string(),
                    token_attributes: vec![TokenAttribute {
                        name: "power".to_string(),
                        value: 10,
                    }],
                }],
            },
        };
        app.execute_contract(
            Addr::unchecked("admin"),
            contract_addr.clone(),
            &update_metadata_msg,
            &[],
        )
        .unwrap();
    }

    #[test]
    fn test_query_state() {
        let mut app = App::default();
        let code_id = app.store_code(contract_shinoid());
        let contract_addr = app
            .instantiate_contract(
                code_id,
                Addr::unchecked("admin"),
                &mock_instantiate_msg(),
                &[],
                "Shinoid",
                None,
            )
            .unwrap();

        let query_msg = QueryMsg::GetState {};
        let res: crate::msg::QueryStateResponse = app
            .wrap()
            .query_wasm_smart(contract_addr, &query_msg)
            .unwrap();
        assert_eq!(res.local_chain_prefix, "orai");
    }
}