# Helm lint precision

Method: seed 20261204, random sample of up to 50 findings per rule from `sudsy lint` (`prefer-include` turned on) over the corpus of tests/conformance/fetch-helm-corpus.sh (`python3 -I scripts/evidence_helm_checks.py <sudsy> <sample>`); each finding judged TRUE or FALSE from its source line and file by a reader that did not write the rules (a Haiku helper). `undefined-function` and `unmatched-end` have no finding on the corpus (kept for their source: Go's parser stops at both). A first run of `undefined-function` reported `any` and `all` (13 false findings); the function list was then checked against `helm template` 3.16.4 on every function word of the corpus (3,180 words; only those two were missing).

| rule | findings | judged | true | precision % |
|---|---|---|---|---|
| prefer-include | 4006 | 50 | 50 | 100.0 |
| no-removed-helm2-object | 3 | 3 | 3 | 100.0 |
| namespace-define-name | 303 | 50 | 50 | 100.0 |
| **all rules** | 4312 | 103 | 103 | 100.0 |

## Judged findings

prefer-include:
- T traefik__traefik-helm-chart/traefik/templates/service.yaml:58: real template action with name, not a comment
- T argoproj__argo-helm/charts/argo-cd/templates/argocd-notifications/networkpolicy.yaml:5: real template action in name field
- T prometheus-community__helm-charts/charts/prometheus-adapter/templates/certmanager.yaml:32: real template action in secretName
- T DataDog__helm-charts/charts/datadog/templates/rbac.yaml:5: real template action in name field
- T taylorsilva__concourse-helm/templates/web-secrets.yaml:59: real template action in secret value
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/prometheus-operator/admission-webhooks/job-patch/role.yaml:27: real template action in resourceNames list
- T apache__airflow/chart/templates/triggerer/triggerer-deployment.yaml:199: real template action in mountPath
- T apache__airflow/chart/templates/secrets/pgbouncer-certificates-secret.yaml:27: real template action in name field
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/grafana/configmaps-datasources.yaml:7: real template action in name field
- T grafana__helm-charts/charts/enterprise-metrics/templates/querier-svc.yaml:6: real template action in app label
- T grafana__helm-charts/charts/enterprise-metrics/templates/gateway-dep.yaml:23: real template action in app label, not comment text
- T grafana__helm-charts/charts/enterprise-metrics/templates/alertmanager-statefulset.yaml:48: real template action in app label, not comment text
- T DataDog__helm-charts/charts/datadog/templates/helm-check-rbac.yaml:2: real template action in apiVersion
- T DataDog__helm-charts/charts/datadog/templates/_daemonset-volumes-linux.yaml:259: real template action in hostPath path
- T DataDog__helm-charts/charts/datadog/templates/daemonset.yaml:43: real template action in name field
- T open-telemetry__opentelemetry-helm-charts/charts/opentelemetry-target-allocator/templates/clusterRole.yaml:5: real template action in namespace field
- T open-telemetry__opentelemetry-helm-charts/charts/opentelemetry-operator/templates/admission-webhooks/operator-webhook.yaml:72: real template action in service name
- T prometheus-community__helm-charts/charts/prometheus-cloudwatch-exporter/templates/clusterrole.yaml:14: real template action inside quoted YAML flow string
- T grafana__helm-charts/charts/enterprise-metrics/templates/ingester-statefulset.yaml:67: real template action in serviceAccountName
- T zalando__postgres-operator/charts/postgres-operator/templates/serviceaccount.yaml:8: real template action in label value
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/exporters/kube-proxy/servicemonitor.yaml:32: real template action in app label
- T apache__airflow/chart/templates/workers/worker-deployment.yaml:251: real template action in mountPath
- T kyverno__kyverno/charts/kyverno/templates/rbac/policies.yaml:5: real template action in name field
- T kyverno__kyverno/charts/kyverno/templates/rbac/_helpers.tpl:27: real template action opening define body
- T prometheus-community__helm-charts/charts/prometheus-pingmesh-exporter/templates/servicemonitor.yaml:53: real template action in matchNames list
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/exporters/kube-controller-manager/servicemonitor.yaml:5: real template action in name field
- T elastic__helm-charts/elasticsearch/templates/statefulset.yaml:326: real template action in env value
- T DataDog__helm-charts/charts/datadog/templates/_container-host-profiler.yaml:58: real template action in mountPath
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/grafana/dashboards-1.14/k8s-windows-cluster-rsrc-use.yaml:11: real template action in namespace field
- T csye7125-su24-team05__kube-prometheus-stack/templates/grafana/dashboards-1.14/k8s-windows-node-rsrc-use.yaml:11: real template action in namespace field
- T hashicorp__vault-helm/templates/server-headless-service.yaml:14: real template action in name field
- T jetstack__cert-manager/deploy/charts/cert-manager/templates/rbac.yaml:216: real template action in name field
- T akinanny__erpnext/templates/job-backup.yaml:68: real template action in claimName
- T divanikus__seaweedfs-helm/templates/volume/volume-service.yaml:5: real template action in name field
- T devopsmap1__prom_grafana/templates/exporters/kube-proxy/servicemonitor.yaml:5: real template action in name field
- T elastic__helm-charts/kibana/templates/deployment.yaml:110: real template action in env value
- T hashicorp__vault-helm/templates/csi-daemonset.yaml:11: real template action in name field
- T prometheus-community__helm-charts/charts/prometheus-pgbouncer-exporter/templates/role.yaml:8: real template action in chart label
- T open-telemetry__opentelemetry-helm-charts/charts/opentelemetry-operator/templates/admission-webhooks/operator-webhook.yaml:176: real template action in service name
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/exporters/kube-scheduler/endpoints.yaml:5: real template action in name field
- T prometheus-community__helm-charts/charts/alertmanager-snmp-notifier/templates/deployment.yaml:108: real template action in secret name
- T prometheus-community__helm-charts/charts/prometheus-blackbox-exporter/templates/poddisruptionbudget.yaml:5: real template action in name field
- T kubernetes__ingress-nginx/charts/ingress-nginx/templates/_helpers.tpl:137: real template action in part-of label
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/grafana/configmaps-datasources.yaml:86: real template action in url
- T kyverno__kyverno/charts/kyverno/templates/admission-controller/deployment.yaml:255: real template action in env value
- T eveld__prometheus-instruqt/templates/alertmanager-deployment.yaml:38: real template action in container name
- T hashicorp__vault-helm/templates/server-disruptionbudget.yaml:6: real template action line, not comment
- T apache__airflow/chart/templates/_helpers.yaml:104: real template action in secret name
- T prometheus-community__helm-charts/charts/prometheus-cloudwatch-exporter/templates/servicemonitor.yaml:9: real template action in name field
- T prometheus-community__helm-charts/charts/kube-prometheus-stack/templates/exporters/kube-etcd/endpoints.yaml:5: real template action in name field

no-removed-helm2-object:
- T lsheiba__fast-neural-style-gpu/templates/service.yaml:10: .Release.Time real reference in action
- T lsheiba__fast-neural-style-gpu/templates/deployment.yaml:10: .Release.Time real reference in action
- T lsheiba__caffe2-tutorials-gpu/templates/service.yaml:10: .Release.Time real reference in action

namespace-define-name:
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1640: define name verify-otlp-endpoint-port has no dot
- T DataDog__helm-charts/charts/datadog/templates/_container-trace-agent.yaml:1: define name container-trace-agent has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:184: define name check-dca-version has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:332: define name kueue-cluster-agent-version-supported has no dot
- T jetstack__cert-manager/make/config/pebble/chart/templates/_helpers.tpl:5: define name name has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:963: define name should-mount-fips-configmap has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:231: define name gke-autopilot-workloadallowlists-enabled has no dot
- T DataDog__helm-charts/charts/datadog/templates/_container-fips-proxy.yaml:38: define name linux-container-fips-proxy-cfg-volumemount has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1283: define name agents-install-otel-gateway-configmap-name has no dot
- T DataDog__helm-charts/charts/private-action-runner/templates/_helpers.tpl:76: define name rbacRule has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:420: define name should-enable-host-profiler has no dot
- T apache__airflow/chart/templates/_helpers.yaml:1103: define name container_extra_envs has no dot
- T DataDog__helm-charts/charts/datadog/templates/_ac-agent-sidecar-env.yaml:1: define name ac-agent-sidecar-env has no dot
- T apache__airflow/chart/templates/_helpers.yaml:203: define name celery_result_backend_configured has no dot
- T apache__airflow/chart/templates/_helpers.yaml:427: define name airflow_image has no dot
- T DataDog__helm-charts/charts/datadog/templates/_containers-init-windows.yaml:1: define name containers-init-windows has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:914: define name should-enable-system-probe has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:98: define name should-render-discovery-config has no dot
- T apache__airflow/chart/templates/_helpers.yaml:1090: define name externalContainerSecurityContext has no dot
- T apache__airflow/chart/templates/_helpers.yaml:903: define name dag_processor_liveness_check_command has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1034: define name should-enable-security-agent-cws-integration has no dot
- T DataDog__helm-charts/charts/datadog-operator/templates/_helpers.tpl:93: define name is-valid-endpoint-config-data has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:2230: define name operator-subchart-deployment-name has no dot
- T apache__airflow/chart/templates/_helpers.yaml:871: define name wait-for-migrations-command has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:2249: define name configstream-enabled has no dot
- T apache__airflow/chart/templates/_helpers.yaml:223: define name custom_airflow_environment has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:832: define name ddot-ebpf-image has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:145: define name should-enable-config-sync-for-direct-send has no dot
- T DataDog__helm-charts/charts/datadog/templates/_containers-common-env.yaml:160: define name containers-cluster-agent-env has no dot
- T prometheus-community__helm-charts/charts/prometheus-mysql-exporter/templates/_helpers.tpl:95: define name render_mysql_targets has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1680: define name datadog-remoteConfiguration-enabled has no dot
- T redpanda-data__helm-charts/charts/connectors/templates/tests/01-mm2-values.yaml:17: define name curl-options has no dot, real define action
- T hashicorp__vault-helm/templates/_helpers.tpl:1178: define name imagePullSecrets has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1506: define name additional-env-entries has no dot
- T horizoncd__deployment/templates/_helpers.tpl:61: define name memoryLimit has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:2329: define name configstream-consumer-env has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:880: define name private-action-runner-packet-capture-socket-dir has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:2070: define name should-add-host-path-for-etc-group has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:36: define name get-cluster-agent-version has no dot
- T apache__airflow/chart/templates/_helpers.yaml:461: define name airflow_image_for_migrations has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:1887: define name should-enable-sbom-container-image-collection has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:446: define name host-profiler-seccomp-profile has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:458: define name host-profiler-seccomp-name has no dot
- T apache__airflow/chart/templates/_helpers.yaml:212: define name keda_airflow_environment has no dot
- T apache__airflow/chart/templates/_helpers.yaml:735: define name airflow_local_setting_path has no dot
- T DataDog__helm-charts/charts/datadog/templates/_container-resources.yaml:10: define name default-system-probe-container-resources has no dot
- T apache__airflow/chart/templates/_helpers.yaml:675: define name airflow_dags has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:985: define name should-enable-compliance has no dot
- T DataDog__helm-charts/charts/datadog/templates/_helpers.tpl:2261: define name ksm-pod-collection-on-node-supported has no dot
- T horizoncd__deployment/templates/_helpers.tpl:41: define name cpuLimit has no dot

