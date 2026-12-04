use std::{collections::HashSet, time::Instant};

use landscape_common::{config::DEFAULT_FLOW_ID, dns::rule::DNSRuleConfig};

use super::{DnsConfigError, DnsCoordinator};
use crate::server::{FlowDependencySelector, FlowRuntimeRefreshKind};

impl DnsCoordinator {
    pub async fn refresh_all(&self, kind: FlowRuntimeRefreshKind) -> Result<usize, DnsConfigError> {
        let time = Instant::now();
        let mut flow_rules = self.source.all_flow_rules().await?;
        let redirect_flow_ids = self.source.redirect_flow_ids().await?;
        let dynamic_redirect_flow_ids = self.source.dynamic_redirect_flow_ids().await?;
        let tracked_flow_ids = self.server.tracked_flow_ids().await;

        let mut flow_ids = flow_rules.keys().copied().collect::<HashSet<_>>();
        flow_ids.extend(tracked_flow_ids);
        flow_ids.extend(redirect_flow_ids);
        flow_ids.extend(dynamic_redirect_flow_ids);

        for flow_id in &flow_ids {
            let rules = flow_rules.remove(flow_id).unwrap_or_default();
            self.refresh_flow_with_rules(*flow_id, rules, kind).await?;
        }
        tracing::info!(
            "refresh all dns flows: flow_count: {}, {:?}ms",
            flow_ids.len(),
            time.elapsed().as_millis()
        );
        Ok(flow_ids.len())
    }

    pub async fn refresh_flow(
        &self,
        flow_id: u32,
        kind: FlowRuntimeRefreshKind,
    ) -> Result<(), DnsConfigError> {
        let rules = self.source.flow_rules(flow_id).await?;
        self.refresh_flow_with_rules(flow_id, rules, kind).await
    }

    pub async fn refresh_flows(
        &self,
        flow_ids: Vec<u32>,
        kind: FlowRuntimeRefreshKind,
    ) -> Result<(), DnsConfigError> {
        for flow_id in flow_ids {
            self.refresh_flow(flow_id, kind).await?;
        }
        Ok(())
    }

    pub async fn refresh_dependent_flows(
        &self,
        selector: FlowDependencySelector,
        kind: FlowRuntimeRefreshKind,
    ) -> Result<usize, DnsConfigError> {
        let flow_ids = self.server.flows_matching_dependencies(&selector).await;
        let count = flow_ids.len();
        self.refresh_flows(flow_ids, kind).await?;
        Ok(count)
    }

    async fn refresh_flow_with_rules(
        &self,
        flow_id: u32,
        mut rules: Vec<DNSRuleConfig>,
        kind: FlowRuntimeRefreshKind,
    ) -> Result<(), DnsConfigError> {
        // 没配任何 DNS 规则的 flow 继承默认 flow 的规则。
        //
        // 不继承的话，`ResolveChain` 的 `find_match` 会落空，直接给该 flow 下的
        // 所有查询回 `NoError` + 0 条记录 —— 客户端只要被划进任何一条分流规则
        // （指定走某个 WAN、或者走 mihomo 的 TUN），域名就全部解析不出来，
        // 而纯 IP 访问完全正常，非常难判。实测：同一个客户端加规则前
        // `dig www.baidu.com` 正常，加规则后立刻变成空答案，删规则又恢复。
        //
        // 继承只补 resolve 规则，本 flow 自己的 redirect 规则照旧生效
        // （`flow_bundle` 仍然按 `flow_id` 取 redirect）。
        if flow_id != DEFAULT_FLOW_ID && rules.is_empty() {
            rules = self.source.flow_rules(DEFAULT_FLOW_ID).await?;
        }
        tracing::info!("refresh dns rule: flow_id: {flow_id}");
        let time = Instant::now();
        let bundle = self.source.flow_bundle(flow_id, rules).await?;
        let (redirect_engine, resolve_engine, dependencies) = self
            .builder
            .build_flow(
                flow_id,
                bundle.rules,
                bundle.redirects,
                bundle.dynamic_redirects,
                bundle.upstreams,
            )
            .await;

        self.server
            .refresh_flow_runtime_kind(flow_id, redirect_engine, resolve_engine, dependencies, kind)
            .await;
        tracing::info!(
            "[flow_id: {flow_id}] build and refresh DNS runtime: {:?}ms",
            time.elapsed().as_millis()
        );
        Ok(())
    }
}
