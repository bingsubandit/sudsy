# Precision of the Gradle rules
Method: up to 50 findings per rule, seeded sample of scripts/evidence_gradle_lint.py (seed 20261204), judged true or false by a reader that did not write the rules (a Haiku helper), reading the line and its context (full file where the context was not enough). The six rules no-build-tools-version, no-deprecated-sdk-version, no-main-class-name, no-removed-configuration, no-task-create and unused-variable were re-sampled after fixes (new sample, same seed); the other rows are from the earlier sample.

| rule | findings | sampled | true | precision | false findings |
|---|---|---|---|---|---|
| no-build-dir | 123 | 50 | 47 | 94 | `spring-projects__spring-framework/settings.gradle:43` local `buildDir` variable, not the property; `spring-projects__spring-framework/settings.gradle:46` local variable, not the property; `spring-projects__spring-framework/settings.gradle:47` local variable, not the property |
| no-build-tools-version | 33 | 33 | 33 | 100 | |
| no-constant-assert | 1 | 1 | 1 | 100 | |
| no-convention-java-compatibility | 18 | 18 | 18 | 100 | |
| no-deprecated-sdk-version | 168 | 50 | 49 | 98 | `google__ExoPlayer/constants.gradle:25` `targetSdkVersion` in `project.ext {}`, not the DSL |
| no-dynamic-version | 42 | 42 | 42 | 100 | |
| no-gstring-map-key | 2 | 2 | 0 | 0 | `apache__beam/release/go-licenses/common.gradle:40` map only passed to docker plugin, never looked up; `apache__solr/gradle/documentation/render-javadoc.gradle:75` map only iterated, key used as string (off by default: below 90%, on in preset:gradle/modern) |
| no-interpolation-in-single-quotes | 8 | 8 | 0 | 0 | `elastic__elasticsearch/build-tools-internal/src/main/groovy/elasticsearch.fips.gradle:96` literal `${ES_PATH_CONF}` meant for JVM expansion; `elastic__elasticsearch/build-tools-internal/src/main/groovy/elasticsearch.fips.gradle:97` same; `elastic__elasticsearch/build-tools-internal/src/main/groovy/elasticsearch.fips.gradle:98` same; `hibernate__hibernate-orm/local-build-plugins/build.gradle:110` `${prefix}` is spotless regex group reference; `hibernate__hibernate-orm/local-build-plugins/src/main/groovy/local.code-quality.gradle:87` same; `hibernate__hibernate-orm/shared/config/spotless/source-headers.gradle:54` same; `hibernate__hibernate-orm/tooling/hibernate-dialect-provider/hibernate-dialect-provider-tooling.gradle:170` same; `spring-projects__spring-boot/build-plugin/spring-boot-antlib/build.gradle:42` literal placeholder text to replace (off by default: below 90%, on in preset:gradle/modern) |
| no-jcenter | 23 | 23 | 23 | 100 | |
| no-legacy-apply-plugin | 678 | 50 | 50 | 100 | |
| no-lint-options | 56 | 50 | 50 | 100 | |
| no-main-class-name | 8 | 8 | 8 | 100 | |
| no-removed-archive-property | 1 | 1 | 1 | 100 | |
| no-removed-configuration | 13 | 13 | 13 | 100 | |
| no-task-create | 11 | 11 | 11 | 100 | |
| no-upload-archives | 1 | 1 | 1 | 100 | |
| unused-import | 21 | 21 | 21 | 100 | |
| unused-variable | 20 | 20 | 20 | 100 | |
</content>
