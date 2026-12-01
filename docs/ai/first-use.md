# First-use sweep

Latest results of `scripts/first-use.sh`: Sudsy with default settings (no `sudsy.yaml`) on 109 well-known repositories, each cloned shallow at the commit in the table. The script deletes each clone after its run; its outputs stay in `$CARGO_TARGET_DIR/firstuse/` (per repo: `NAME.summary.json`, `NAME.samples.json`, `NAME.check.json`, and `evidence/NAME/`, the original file of each crash, unstable and refused file). The findings below are the input for the fixes; fixed findings are marked.

Build: `cargo build --release -p cli` and the C# worker in Release. Linux agent host. Time is wall clock per step; memory is the peak RSS of the step's process (the host has no `/usr/bin/time`).

## Repositories and totals

Each repo runs `check --format json`, then `format`, then `format --check`; a file the second `format --check` still wants to change is unstable. Crash entries count file errors per step (check, format, format --check), so one file can count up to three times.

| repo                                            | commit    | files  | errors | warnings | check s | check MB | format s | format MB | fmtcheck s | crash entries | unstable | refused |
| ----------------------------------------------- | --------- | ------ | ------ | -------- | ------- | -------- | -------- | --------- | ---------- | ------------- | -------- | ------- |
| actions-checkout                                | f548e57e5 | 98     | 104    | 12       | 0.64    | 181.2    | 0.47     | 161.4     | 0.38       | 0             | 0        | 0       |
| ageron-handson-ml3                              | ef1c9f5ab | 45     | 91     | 38       | 0.35    | 271.9    | 0.29     | 281.9     | 0.16       | 2             | 0        | 0       |
| akveo-ngx-admin                                 | dc6a44270 | 454    | 382    | 1        | 0.31    | 156.3    | 0.42     | 148.5     | 0.2        | 0             | 0        | 0       |
| android-architecture-samples                    | ee66e1526 | 98     | 90     | 0        | 0.1     | 71.2     | 0.09     | 50.4      | 0.05       | 2             | 0        | 0       |
| android-compose-samples                         | c7a01f04d | 725    | 606    | 16       | 0.38    | 85.3     | 0.7      | 87.3      | 0.28       | 2             | 0        | 0       |
| android-nowinandroid                            | 2982e63cb | 534    | 379    | 31       | 0.34    | 83.4     | 0.56     | 77.6      | 0.22       | 2             | 0        | 0       |
| ansible-ansible-examples                        | b50586543 | 194    | 289    | 56       | 0.08    | 70.7     | 0.11     | 57.7      | 0.04       | 12            | 0        | 0       |
| apache-commons-lang                             | 102eeb642 | 694    | 577    | 9        | 0.47    | 158.6    | 0.85     | 183.5     | 0.35       | 3             | 0        | 0       |
| apollographql-apollo-server                     | 89486b20b | 237    | 81     | 6        | 0.4     | 162.8    | 0.36     | 151.2     | 0.28       | 0             | 0        | 0       |
| App-vNext-Polly                                 | b00fab782 | 968    | 702    | 4        | 10.05   | 152.1    | 2.77     | 154.9     | 2.31       | 0             | 0        | 0       |
| argoproj-argocd-example-apps                    | 8088f4c0d | 83     | 63     | 0        | 0.07    | 52.0     | 0.05     | 40.5      | 0.02       | 8             | 0        | 0       |
| AutoMapper-AutoMapper                           | 79d10deec | 589    | 464    | 4        | 7.5     | 119.8    | 1.8      | 123.3     | 1.6        | 0             | 0        | 0       |
| axios-axios                                     | a13830481 | 501    | 347    | 32       | 0.59    | 174.1    | 0.68     | 170.8     | 0.48       | 0             | 0        | 0       |
| bufbuild-protovalidate                          | 804b60872 | 304    | 116    | 1        | 0.21    | 140.3    | 0.22     | 137.4     | 0.16       | 2             | 0        | 0       |
| BurntSushi-ripgrep                              | 3e85c6c14 | 51     | 38     | 9        | 0.13    | 83.1     | 0.12     | 76.2      | 0.1        | 2             | 0        | 0       |
| charmbracelet-bubbletea                         | f510168f1 | 184    | 8      | 0        | 0.11    | 73.9     | 0.07     | 73.6      | 0.06       | 0             | 0        | 0       |
| coreybutler-nvm-windows                         | 6421542e8 | 46     | 30     | 4        | 0.1     | 86.8     | 0.05     | 75.6      | 0.04       | 0             | 0        | 0       |
| dahlbyk-posh-git                                | bbc5ac380 | 47     | 25     | 31       | 0.13    | 85.4     | 0.1      | 83.3      | 0.06       | 0             | 0        | 0       |
| datacharmer-test_db                             | 56a76a99e | 24     | 23     | 70       | 15.11   | 351.0    | 14.8     | 346.1     | 1.28       | 0             | 0        | 0       |
| dbt-labs-jaffle-shop                            | 5beb145b0 | 40     | 36     | 0        | 0.07    | 68.2     | 0.03     | 40.3      | 0.03       | 30            | 0        | 0       |
| django-django                                   | c896b3e53 | 3618   | 736    | 386      | 2.51    | 186.6    | 2.29     | 202.0     | 1.92       | 114           | 0        | 0       |
| docker-awesome-compose                          | 503c0dcef | 354    | 307    | 32       | 1.82    | 169.2    | 0.79     | 174.9     | 0.64       | 4             | 0        | 0       |
| docker-library-golang                           | e98a74d1f | 29     | 53     | 9        | 0.07    | 64.9     | 0.03     | 43.6      | 0.02       | 2             | 0        | 0       |
| docker-library-postgres                         | 431640c75 | 72     | 74     | 106      | 0.09    | 73.4     | 0.07     | 50.1      | 0.05       | 2             | 0        | 0       |
| elk-zone-elk                                    | dd8bd81de | 496    | 418    | 105      | 0.33    | 116.0    | 0.53     | 124.7     | 0.23       | 0             | 0        | 0       |
| encode-httpx                                    | e347fb5e9 | 100    | 34     | 141      | 0.18    | 106.7    | 0.15     | 91.0      | 0.11       | 0             | 0        | 0       |
| expressjs-express                               | 43fca52d2 | 169    | 166    | 7        | 0.34    | 122.8    | 0.39     | 105.3     | 0.18       | 4             | 0        | 0       |
| facebook-react                                  | edae846a9 | 6941   | 5615   | 618      | 3.71    | 311.1    | 4.67     | 304.2     | 2.7        | 1834          | 2        | 0       |
| fastai-fastbook                                 | 971f0289c | 94     | 85     | 2936     | 0.4     | 191.8    | 0.35     | 191.3     | 0.22       | 4             | 0        | 0       |
| fmtlib-fmt                                      | eff23ba49 | 124    | 110    | 58       | 0.37    | 198.0    | 0.4      | 169.0     | 0.3        | 2             | 0        | 0       |
| geerlingguy-ansible-for-devops                  | 86e1bf800 | 189    | 68     | 23       | 0.08    | 71.0     | 0.07     | 49.6      | 0.04       | 0             | 0        | 0       |
| geerlingguy-ansible-role-docker                 | 5daab4957 | 24     | 9      | 5        | 0.06    | 62.2     | 0.03     | 37.3      | 0.02       | 0             | 0        | 0       |
| Genymobile-scrcpy                               | c939183a7 | 357    | 320    | 51       | 0.23    | 80.2     | 0.34     | 82.4      | 0.13       | 2             | 0        | 0       |
| gin-gonic-gin                                   | eb4d4b52e | 122    | 8      | 1        | 0.2     | 108.8    | 0.13     | 102.2     | 0.12       | 0             | 0        | 0       |
| golang-example                                  | 7f05d2178 | 55     | 16     | 4        | 0.23    | 82.1     | 0.17     | 68.5      | 0.11       | 0             | 0        | 0       |
| google-googletest                               | 29c6d6314 | 237    | 212    | 55       | 0.47    | 154.7    | 0.51     | 149.5     | 0.35       | 2             | 0        | 0       |
| google-gson                                     | 2bc8b5ea5 | 310    | 321    | 18       | 0.22    | 86.3     | 0.35     | 80.5      | 0.15       | 2             | 0        | 0       |
| googleapis-googleapis                           | fc38bc195 | 8628   | 4750   | 17       | 5.02    | 341.0    | 4.3      | 411.0     | 2.52       | 8             | 0        | 0       |
| GoogleCloudPlatform-microservices-demo          | c7cb6d5bf | 305    | 301    | 343      | 2.26    | 106.3    | 0.71     | 119.3     | 0.59       | 28            | 0        | 0       |
| gothinkster-angular-realworld-example-app       | a7a19c511 | 79     | 47     | 5        | 0.1     | 100.4    | 0.08     | 70.1      | 0.04       | 0             | 0        | 0       |
| graphql-graphql-js                              | 32e9bf174 | 573    | 35     | 1        | 0.46    | 176.2    | 0.35     | 183.8     | 0.33       | 0             | 0        | 0       |
| graphql-swapi-graphql                           | 8c0bf5868 | 54     | 36     | 0        | 0.1     | 105.5    | 0.08     | 90.5      | 0.07       | 10            | 0        | 0       |
| grpc-ecosystem-grpc-gateway                     | ccbd7fb7b | 617    | 92     | 10       | 0.54    | 187.0    | 0.51     | 209.9     | 0.48       | 2             | 0        | 0       |
| guzzle-guzzle                                   | ba6574fd9 | 182    | 123    | 7        | 0.4     | 193.7    | 0.38     | 196.4     | 0.26       | 0             | 0        | 0       |
| h5bp-html5-boilerplate                          | 7fa0bd6c9 | 62     | 16     | 11       | 0.1     | 78.2     | 0.07     | 62.3      | 0.05       | 0             | 0        | 0       |
| hashicorp-learn-terraform-provision-eks-cluster | 20816e4bc | 7      | 1      | 0        | 0.05    | 50.5     | 0.02     | 36.1      | 0.01       | 0             | 0        | 0       |
| heartcombo-devise                               | 05811fb83 | 221    | 154    | 6        | 0.11    | 101.4    | 0.14     | 78.0      | 0.06       | 18            | 0        | 0       |
| heroku-node-js-getting-started                  | d33649d5e | 13     | 8      | 0        | 0.09    | 63.7     | 0.04     | 57.8      | 0.02       | 0             | 0        | 0       |
| heroku-python-getting-started                   | 561bc55e4 | 28     | 4      | 1        | 0.06    | 55.0     | 0.02     | 41.4      | 0.02       | 0             | 0        | 0       |
| heroku-ruby-getting-started                     | ca4d54f40 | 61     | 12     | 0        | 0.06    | 59.4     | 0.03     | 45.6      | 0.02       | 0             | 0        | 0       |
| huntabyte-shadcn-svelte                         | 23daf0e26 | 6066   | 5046   | 434      | 1.09    | 187.3    | 4.32     | 182.6     | 0.74       | 2             | 0        | 0       |
| InsertKoinIO-koin                               | d486a5e87 | 720    | 655    | 109      | 0.79    | 87.1     | 0.97     | 82.9      | 0.54       | 3             | 0        | 1       |
| jakevdp-PythonDataScienceHandbook               | d66231454 | 171    | 143    | 14       | 0.36    | 254.4    | 0.43     | 306.0     | 0.19       | 2             | 0        | 0       |
| JamesNK-Newtonsoft.Json                         | 52fa3aef1 | 1003   | 947    | 65       | 11.44   | 370.2    | 3.36     | 355.3     | 2.82       | 1             | 0        | 0       |
| jbogard-MediatR                                 | 1fad4c7a3 | 212    | 168    | 4        | 4.38    | 83.3     | 0.98     | 76.4      | 0.89       | 0             | 0        | 0       |
| jekyll-jekyll                                   | 97c3bdc82 | 657    | 340    | 32       | 0.47    | 145.4    | 0.61     | 131.7     | 0.34       | 30            | 0        | 0       |
| jessfraz-dockerfiles                            | 8ff991327 | 250    | 246    | 176      | 0.1     | 64.0     | 0.17     | 49.1      | 0.04       | 4             | 0        | 0       |
| jqlang-jq                                       | 5c001b18d | 125    | 107    | 32       | 0.47    | 250.6    | 0.35     | 259.9     | 0.31       | 2             | 0        | 0       |
| junegunn-fzf                                    | ed173e71e | 138    | 26     | 21       | 0.31    | 170.8    | 0.27     | 149.3     | 0.19       | 0             | 0        | 0       |
| Kotlin-kotlinx.coroutines                       | 7f4d6cf24 | 1190   | 1047   | 3829     | 1.24    | 129.3    | 1.85     | 121.1     | 0.87       | 4             | 0        | 0       |
| kubernetes-examples                             | 22934a040 | 429    | 305    | 219      | 0.25    | 77.0     | 0.31     | 63.6      | 0.14       | 4             | 0        | 0       |
| kubernetes-sigs-kustomize                       | 046e4a161 | 1370   | 494    | 253      | 0.7     | 129.5    | 0.88     | 141.0     | 0.51       | 10            | 0        | 0       |
| laravel-laravel                                 | f32d7019c | 58     | 19     | 2        | 0.08    | 76.1     | 0.05     | 60.2      | 0.03       | 0             | 0        | 0       |
| lodash-lodash                                   | 2b5e6f739 | 83     | 110    | 301      | 1.18    | 295.5    | 1.11     | 324.6     | 0.69       | 0             | 0        | 0       |
| massgravel-Microsoft-Activation-Scripts         | 6cfd6f455 | 12     | 12     | 0        | 0.14    | 149.8    | 0.13     | 153.7     | 0.09       | 0             | 0        | 0       |
| microsoft-vscode-extension-samples              | ea85cf901 | 1073   | 892    | 6        | 0.47    | 161.3    | 0.91     | 173.5     | 0.28       | 2             | 0        | 0       |
| mybatis-mybatis-3                               | 6738ef988 | 2078   | 1673   | 3        | 0.68    | 128.9    | 1.78     | 139.7     | 0.54       | 10            | 0        | 0       |
| nestjs-nest                                     | 50e2c1928 | 2791   | 869    | 27       | 1.17    | 184.7    | 1.55     | 169.1     | 0.82       | 2             | 0        | 0       |
| nlohmann-json                                   | 322063822 | 1272   | 1085   | 203      | 1.79    | 295.0    | 2.29     | 264.0     | 1.29       | 10            | 1        | 0       |
| nvm-sh-nvm                                      | 585b6ec91 | 53     | 45     | 149      | 0.3     | 90.4     | 0.18     | 81.1      | 0.15       | 10            | 0        | 0       |
| ohmyzsh-ohmyzsh                                 | f8277e504 | 456    | 316    | 83       | 0.41    | 96.5     | 0.51     | 98.2      | 0.29       | 16            | 0        | 0       |
| pallets-click                                   | 08b803cf3 | 163    | 59     | 139      | 0.28    | 109.5    | 0.21     | 97.3      | 0.16       | 0             | 0        | 0       |
| pallets-flask                                   | 49943b5a9 | 138    | 42     | 9        | 0.11    | 93.9     | 0.08     | 84.7      | 0.08       | 4             | 0        | 0       |
| pester-Pester                                   | d59a2c985 | 378    | 129    | 14       | 3.25    | 142.5    | 1.08     | 142.4     | 0.98       | 0             | 0        | 0       |
| PowerShell-PSScriptAnalyzer                     | 0151b9daf | 606    | 556    | 65       | 5.87    | 152.5    | 1.81     | 170.3     | 1.45       | 14            | 0        | 0       |
| prettier-prettier                               | 182e1a3e5 | 7922   | 7878   | 1800     | 2.16    | 199.4    | 4.6      | 146.7     | 1.61       | 3332          | 0        | 0       |
| psf-black                                       | 573c81eb4 | 543    | 433    | 9571     | 0.63    | 230.3    | 0.6      | 246.2     | 0.35       | 15            | 0        | 0       |
| psf-requests                                    | 3c7baaa05 | 77     | 25     | 33       | 0.17    | 108.0    | 0.13     | 78.1      | 0.09       | 0             | 0        | 0       |
| pytest-dev-pytest                               | 83fd69e14 | 338    | 50     | 79       | 0.35    | 125.6    | 0.24     | 116.8     | 0.25       | 0             | 0        | 0       |
| reddit-archive-reddit                           | 753b17407 | 769    | 4437   | 650      | 0.62    | 250.3    | 0.76     | 226.7     | 0.42       | 540           | 0        | 0       |
| redis-redis                                     | 15d19442c | 1586   | 1513   | 669      | 1.36    | 255.7    | 2.09     | 249.7     | 0.95       | 3             | 0        | 0       |
| rubocop-rubocop                                 | aeecee7ea | 2176   | 365    | 171      | 1.12    | 231.3    | 1.22     | 232.8     | 0.93       | 0             | 0        | 0       |
| rust-lang-mdBook                                | 656301c92 | 562    | 133    | 38       | 0.41    | 166.4    | 0.34     | 143.2     | 0.28       | 2             | 0        | 0       |
| scrapy-scrapy                                   | d2052b866 | 602    | 68     | 107      | 0.39    | 103.4    | 0.28     | 92.5      | 0.25       | 4             | 0        | 0       |
| serilog-serilog                                 | 38627ab98 | 450    | 362    | 1        | 5.85    | 99.3     | 1.42     | 93.1      | 1.34       | 5             | 0        | 0       |
| sidekiq-sidekiq                                 | 57a3e3629 | 273    | 135    | 15       | 0.26    | 107.0    | 0.23     | 113.3     | 0.14       | 0             | 0        | 0       |
| sinatra-sinatra                                 | 2e3f79139 | 183    | 75     | 14       | 0.23    | 124.1    | 0.2      | 110.0     | 0.1        | 0             | 0        | 0       |
| sindresorhus-got                                | c196ad006 | 217    | 207    | 12       | 0.52    | 208.0    | 0.47     | 202.1     | 0.33       | 0             | 0        | 0       |
| spf13-cobra                                     | adbc88139 | 60     | 17     | 2        | 0.15    | 95.6     | 0.11     | 85.0      | 0.08       | 0             | 0        | 0       |
| spf13-viper                                     | 528f7416c | 53     | 8      | 0        | 0.1     | 82.4     | 0.07     | 63.9      | 0.05       | 0             | 0        | 0       |
| spring-projects-spring-petclinic                | 6b2ad3e46 | 98     | 85     | 4        | 0.31    | 148.6    | 0.29     | 145.3     | 0.23       | 2             | 0        | 0       |
| sqlalchemy-alembic                              | a10b6da89 | 155    | 113    | 67       | 0.19    | 108.0    | 0.18     | 101.7     | 0.13       | 0             | 0        | 0       |
| sqlalchemy-mako                                 | 14889bc0f | 115    | 93     | 237      | 0.11    | 77.6     | 0.07     | 64.3      | 0.05       | 24            | 0        | 0       |
| sqlfluff-sqlfluff                               | 7b0270317 | 6539   | 6422   | 344      | 2.82    | 238.9    | 5.05     | 251.0     | 2.29       | 722           | 0        | 0       |
| square-moshi                                    | 889013ec2 | 170    | 96     | 160      | 0.24    | 92.6     | 0.22     | 82.0      | 0.13       | 0             | 0        | 0       |
| square-okhttp                                   | 0d4911ee3 | 788    | 614    | 56       | 0.95    | 142.7    | 1.28     | 130.5     | 0.68       | 4             | 0        | 0       |
| sveltejs-kit                                    | cc9f767c5 | 3176   | 1261   | 126      | 1.03    | 189.0    | 1.7      | 196.5     | 0.78       | 4             | 0        | 0       |
| sveltejs-realworld                              | df7967080 | 53     | 49     | 11       | 0.07    | 63.4     | 0.07     | 53.3      | 0.03       | 0             | 0        | 0       |
| symfony-demo                                    | f42980c69 | 136    | 97     | 8        | 0.08    | 80.2     | 0.09     | 74.4      | 0.05       | 0             | 0        | 0       |
| terraform-aws-modules-terraform-aws-eks         | 25c846a38 | 161    | 40     | 26       | 0.44    | 128.0    | 0.36     | 118.3     | 0.28       | 0             | 0        | 0       |
| terraform-aws-modules-terraform-aws-vpc         | de96717ff | 110    | 25     | 13       | 0.29    | 102.0    | 0.26     | 111.9     | 0.2        | 0             | 0        | 0       |
| tiangolo-fastapi                                | 05e6df7e9 | 3058   | 1389   | 2646     | 4.52    | 210.3    | 5.44     | 195.4     | 3.46       | 0             | 0        | 0       |
| tomastrajan-angular-ngrx-material-starter       | 3d95daa95 | 234    | 156    | 7        | 0.14    | 106.5    | 0.19     | 111.1     | 0.09       | 0             | 0        | 0       |
| toml-lang-toml                                  | beacf5736 | 8      | 4      | 1        | 0.08    | 54.5     | 0.05     | 40.8      | 0.04       | 0             | 0        | 0       |
| twbs-bootstrap                                  | ace67b724 | 505    | 398    | 39       | 0.58    | 205.3    | 0.59     | 192.9     | 0.4        | 0             | 0        | 0       |
| vercel-next.js                                  | 7225f6786 | 30453  | 26739  | 557      | 6.84    | 483.0    | 15.01    | 427.9     | 5.44       | 68            | 7        | 0       |
| vuejs-core                                      | 6a04291c8 | 648    | 591    | 37       | 0.81    | 225.5    | 1.02     | 195.9     | 0.66       | 4             | 0        | 0       |
| vuejs-pinia                                     | 855b71be1 | 319    | 242    | 19       | 0.34    | 119.2    | 0.36     | 102.7     | 0.25       | 8             | 0        | 0       |
| vuejs-vitepress                                 | 40b2e0907 | 668    | 550    | 53       | 0.95    | 150.2    | 1.23     | 151.4     | 0.69       | 6             | 0        | 0       |
| **total**                                       | 109 repos | 114734 | 88583  | 29042    | 130.2   | max 483  | 115.0    | max 428   | 57.3       | 6976          | 24       | 1       |

No repo was skipped. The first 29 repositories are the first sweep; 80 more were added so that every language of the README support table has about three real-world repositories (more for JavaScript/TypeScript, Python, Go, Java and C#): lodash, axios, prettier, nest, vue core; click, httpx, pytest, scrapy; fzf, viper, bubbletea; gson, commons-lang, mybatis; Newtonsoft.Json, serilog, AutoMapper; fmt, nlohmann/json, googletest, redis, jq; three Terraform modules; three Ansible repos; three Angular apps; laravel, symfony demo, guzzle; mako, alembic, reddit (Mako templates); pinia, vitepress, elk (Vue); svelte realworld, kit, shadcn-svelte; microservices-demo, argocd example apps, kustomize (Kubernetes); Pester, posh-git, PSScriptAnalyzer; sidekiq, rubocop, devise; coroutines, moshi, koin; nowinandroid, architecture-samples, compose-samples (Gradle); googleapis, grpc-gateway, protovalidate; graphql-js, apollo-server, swapi-graphql; three Heroku getting-started apps (Procfile); jaffle-shop, sqlfluff, test_db; nvm-windows, Microsoft-Activation-Scripts, scrcpy (Batch); PythonDataScienceHandbook, handson-ml3, fastbook (Notebook); docker-library postgres and golang, jessfraz/dockerfiles. Swapped in for size: psf/black (for pandas), square/okhttp (guava), jbogard/MediatR (dotnet/runtime), App-vNext/Polly (aspnetcore-docs-samples), sinatra/sinatra (rails). Run with the branch's release build (the formatter fixes of the second-format bugs are in it).

Tracked files per language (`files_by_ext` of each summary, grouped by extension; Kubernetes manifests and Ansible are YAML, Angular templates are `.html`, Notebooks count `.ipynb`):

| language                                  | tracked files | repos with files |
| ----------------------------------------- | ------------- | ---------------- |
| HTML                                      | 1495          | 51               |
| JavaScript / TypeScript                   | 46599         | 47               |
| CSS / SCSS / Less                         | 1994          | 52               |
| JSON / JSONC                              | 7164          | 78               |
| Markdown                                  | 9913          | 109              |
| Python                                    | 6958          | 36               |
| YAML (incl. Ansible, Kubernetes, Actions) | 6083          | 107              |
| Shell                                     | 899           | 49               |
| Dockerfile                                | 344           | 21               |
| SQL                                       | 3218          | 9                |
| Jupyter Notebook                          | 217           | 5                |
| Java                                      | 2651          | 13               |
| Batchfile                                 | 45            | 26               |
| C#                                        | 3106          | 9                |
| PowerShell                                | 631           | 13               |
| Makefile                                  | 134           | 33               |
| TOML                                      | 316           | 40               |
| XML                                       | 1779          | 69               |
| Go                                        | 1844          | 14               |
| CMake                                     | 10            | 3                |
| Kotlin                                    | 3143          | 7                |
| Vue                                       | 504           | 8                |
| Svelte                                    | 3257          | 3                |
| Terraform (HCL)                           | 181           | 4                |
| Angular templates                         | 0             | 0                |
| INI / EditorConfig / .gitignore           | 922           | 105              |
| Ruby                                      | 2582          | 11               |
| Procfile                                  | 5             | 5                |
| GraphQL                                   | 110           | 5                |
| Protobuf                                  | 7748          | 10               |
| C / C++                                   | 2013          | 10               |
| PHP                                       | 233           | 8                |
| Gradle                                    | 31            | 6                |
| Mako                                      | 18            | 2                |

Crash, as the sweep defines it: exit above 1, or a panic-like line. The run has no panic, fatal, stack overflow or abort text in any output. All crash entries are exit 2 on a named file: parse errors on input the parser refuses (findings 9 to 14) and safety refusals (findings 1 to 3). Exit 2 is the documented "a file could not be processed" status (`docs/configuration.md`).

Meaning change and second format, measured with the safety check on (build `-p cli --profile corpus`: release speed with debug assertions; the release build skips the check). `.cargo/tmp/sweep.sh` of the sweep agent is `scripts/first-use.sh` with that binary. Files per language of the same 109 repositories, after the fixes of findings 46 to 51: (a) refused as not valid input (parse error), (b) refused by the safety check (the output would change the meaning; the file stays as it is), (c) changed by a second format. Test inputs of prettier (JS, HTML) and sqlfluff (SQL) are most of (a).

| Language     | (a) parse error | (b) meaning | (c) second format |
| ------------ | --------------- | ----------- | ----------------- |
| JS / TS      | 1061            | 11          | 16                |
| HTML         | 233             | 10          | 0                 |
| SQL          | 328             | 1           | 0                 |
| Markdown     | 3               | 102         | 6                 |
| JSON         | 52              | 0           | 0                 |
| XML          | 16              | 0           | 0                 |
| GraphQL      | 10              | 0           | 0                 |
| Python       | 11              | 1           | 0                 |
| Ruby         | 9               | 0           | 0                 |
| Vue / Svelte | 7               | 0           | 0                 |
| Shell        | 5               | 1           | 0                 |
| Rust         | 4               | 0           | 0                 |
| C / C++      | 1               | 2           | 1                 |
| PowerShell   | 3               | 1           | 1                 |
| Java         | 1               | 0           | 0                 |
| Kotlin       | 0               | 0           | 0                 |
| C#           | 0               | 0           | 2                 |
| other        | 7               | 0           | 0                 |

Of the 102 Markdown files in (b), 76 are fastapi translations and 16 fastbook: `*x*` next to a CJK punctuation mark was restyled to `_x_`, which the parser does not read as emphasis (finding 52, fixed after this run). The rest of (b): prettier's own test inputs (JS comments, instantiation expressions, CData in HTML) and the singles of the open rows in `bugs.md`.

Findings of this run (all fixed, each with a test):

46. **fixed** (the grammar's digit run no longer takes a trailing `_`) · Markdown · `*1*` and `*a1*` restyled to `_1_`, read back as text, refused by the safety check. Hits: fastapi, fastbook, mybatis, nvm, redis, fzf.
47. **fixed** (the closing `---` of front matter may end the file) · Markdown · `---` / `a: 1` / `---` without a final line break read as a thematic break and a heading: refused (kustomize, vscode-extension-samples).
48. **fixed** (a closing fence may end in blanks) · Markdown · `` ``` `` followed by a blank was no closing fence: the fenced block swallowed the rest of the item (kotlinx.coroutines docs).
49. **fixed** (a list of thematic breaks uses `+`, not `*`) · Markdown · `- * * *` / `+ - - -` became `* ***`, one thematic break (prettier test).
50. **fixed** (a `;` between fields of a message literal stays) · Protobuf · `{ c: 1; }` lost its `;`, a token of the tree (protovalidate, 12 files).
51. **fixed** (a comment after a comma makes every argument stand on its own line) · JavaScript · `c(() => {}, 10, // ms` / `);` lost the comment on the second format (next.js, kit); Java `module-info.java` lays out as a body (it was one line with the comments moved); CSS: the blank closing an escape (`\32 `) is not trimmed at a line end, and a trailing comma of a value (`--a: red,;`, `var(--f,)`) stays.
52. **fixed** (only a blank or ASCII punctuation next to `_` lets it open or close) · Markdown · `、*a b*、c` restyled to `_a b_`, not read as emphasis because the parser knows ASCII punctuation only (fastapi ja/zh, 90 files).

## Findings

Each finding gives the kind, the language, the rule or check, a minimal input (checked with the release binary; a reduced input keeps the message, not the meaning), the command, actual against expected, and the hits in the sweep.

### Formatter

1. **fixed** (a comment before a block statement moved into it) · TypeScript/JavaScript · formatter safety check. Input:
   ```text
   (c=>{((2),{s:{}})
   if((s().h)){}g=():g=>{if(n=''){}}
   for(w of a){for(u of s){}}x(...[].p((r).h))//
   {for(;;){}}for(e of a){for(;;i++){}}})
   ```
   `sudsy format --check input.ts`. Actual: `internal error, file not changed: the rewritten source does not parse: Expected a semicolon or an implicit semicolon after a statement`. Expected: formatted output that parses. Hits: 18 files (vercel-next.js 17, actions-checkout `dist/index.js`, which is 1.1 MB and not reduced).

2. **fixed** (the `;` of an empty loop body was dropped; the reduced one-liner is not valid Kotlin) · Kotlin · formatter safety check. Reduced to one line (125 bytes; it is not valid Kotlin, the reducer kept only the message): `class t(){private fun():k fun(){({d(){}}).b}private fun(){((e)){}}fun(){({fun():e{(l){while((a));}}}).i}fun(){({}).b}class s}`. Actual: `Expecting an expression`. Hits: 1 (square-okhttp `HttpOverHttp2Test.kt`).

3. **refused** · JavaScript (minified) · formatter safety check. Actual: `Invalid Character Ⓐ`. Hits: 1 (django `select2.full.min.js`, 79 KB on one line, reduced to 38 KB and not further). The character alone formats fine (`var x = "Ⓐ"`).

4. **fixed** (a comment after the `]` of an inner subscript broke it) · Python · `format`, then `format --check`. Input: `n[t,p[i]#` / `]:p` (a comment inside a subscript in an annotation). Actual: `would reformat`. Expected: stable. Also `x[a,b[i]#c` / `]: p` reproduces. Hits: 1 of the 3 black files (`fmtskip_line_closes_earlier_bracket.py`); the other two are not reduced.

5. **fixed** (a comment after the declaration keyword broke the layout) · JavaScript · `format`, then `format --check`. Input: `let//` / `x=1` (a line comment right after a declaration keyword; `export const//` is the same cause). Hits: 1 (vercel-next.js, `46/output.js` reduces to it); the other vercel files are not reduced.

6. **fixed** (the unclosed fence of a bare marker item is kept as written; the content column of a bare marker is one past it). Before, for the react file only: (its cause was a JS block comment after the last comma of an object, `{ a, /* c */}`) · Markdown · a list item with an indented fence. Input:
   ````text
      -
        ```
        }
       ```
   ````
   Actual: `would reformat`. Hits: 1 (react `docs/passes/28-propagateEarlyReturns.md`).

7. **fixed** (the tuple of a `yield` is laid out like a `return` value) · Python · a tuple `yield` with calls, one line: `def g():rst,econd=(yield get_first.asynq(first_argument),get_second.asynq(second_argument))`. Hits: 1 (black `preview_redundant_yield_parentheses.py`).

8. **fixed except Rust and one C++ file** (the first sweep had 23 unstable files, the 109 repositories 39; 10 are left, all in the Rust and C++ rows of `bugs.md`): fixed are the comments before a leading `;`, a hugged first or last argument that leaves no room, a JSX element or line comment after a `(`, a comment after the dot of a member chain, the test of a nested conditional after a line comment, wrapped rows of an array table, a list that ends the file, a tab in a fence of a block quote, a `<pre>` after a CRLF break, a script template literal and an unparsed Svelte expression, and the JS comment placements of the prettier inputs (a comment after the paren of a declared value, in a unary, in front of a decorator or before a declarator comma, a trailing comma comment that is none), a directive before the closing paren of a call chain, and the PowerShell backtick blank. Open: C++ lambda in a nested macro (`TEST_CASE` context).

### Parse errors (exit 2)

9. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · JavaScript · `Flow is not supported`. Input: `// @flow` / `function f(x: number): number { return x }`. Actual: `1:1: Flow is not supported`. Expected: parsed, or the documented unsupported-dialect status (check `docs/languages.md`). Hits: 843 files (facebook-react 841, vercel-next.js 2), with more Flow errors in the same repo (`Expected ',' or ')' but found ':'`, 28 files).

10. **fixed** (the file names that tools read as JSONC are matchers of `lang-json`: `tsconfig*.json`, `jsconfig*.json`, `devcontainer*.json`, `.eslintrc.json`, ...; 15 of the 19 files parse; the `.postcssrc.json`, `invalid.json` fixtures and the trailing-comma theme file are not such files) · JSON · `comments are not allowed in JSON (use the jsonc dialect)`. Input (any `.json` name): `{` / `  // c` / `  "a": 1` / `}`. Expected: JSONC files that their tools read as JSONC (`tsconfig.json`, `devcontainer.json`, `tsconfig.consumer.json`) parse. Hits: 19 files (vercel-next.js 15, docker-awesome-compose 2, jekyll 1, bootstrap 1). A VS Code theme `.json` with trailing commas is a 20th (microsoft/vscode-extension-samples).

11. **fixed** (the default `target_version` is 3.15; the formatter keeps `lazy` in `lazy from ... import`) · Python · `Cannot use lazy import statement on Python 3.14 (syntax was added in Python 3.15)`. Input: `lazy import os`. Hits: 1 (black `tests/data/cases/python315.py`). Expected: the 3.15 syntax parses, or the version is an option.

12. **fixed** (the worker parses with the `FileBasedProgram` feature) · C# · `'#:' directives can be only used in file-based programs`. Input: `#:package Foo@1.0.0` then `Console.WriteLine(1);`. Hits: 1 (App-vNext/Polly `cake.cs`). Expected: .NET 10 file-based programs parse.

13. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · shell (zsh syntax in a `.sh` file) · `syntax error`. Input: `echo ${(k)parameters[@]}`. Actual: `1:6: syntax error`. Hits: 8 files (ohmyzsh-ohmyzsh). Expected: a decision: zsh is not bash; refuse as an unsupported dialect with a clear message, or parse it.

14. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · HTML templates · `unexpected text`, `unexpected end tag`, `raw character in text`. Input (`.html`): `<a href="{% url "x" %}">y</a>` gives `1:20: unexpected text`. Template files are not HTML. Hits: about 70 files (format step: 43 `unexpected text`, 24 `unexpected end tag`, 6 `raw character in text`; django-django, jekyll, pallets, express, docker, kubernetes).

### Lint, false positives (sampled)

15. **false positive** · Dockerfile · `copy-from-unknown-stage` (warning). Input: `FROM alpine` / `COPY --from=gloursdocker/docker / /`. Docker accepts an image name in `--from`. Expected: no finding. Hits: 26 findings (docker-awesome-compose), 10 of 10 sampled are false positives. **Fixed.**

16. **false positive** · Markdown · `from-first` (error). Input: a `dockerfile` fence in a `.md` file whose first line is `RUN true`. The fence is checked as a whole file. Expected: fence snippets are fragments (or not checked). Hits: 87 findings (nvm, fastapi docs in ten languages, vercel-next.js), 10 of 10 sampled are false positives. **Fixed.**

17. **false positive** · Markdown · `yield-outside-function` (warning) and `invalid-syntax` (error). Input: a `python` fence with `burgers = await get_burgers(2)`. Fences are checked as whole files. Hits: 75 and 70 findings (fastapi docs fences; black docs). Sampled false positives: 5 of 10 and 6 of 10. **Fixed.**

18. **false positive** · CSS, Sass, Less, Markdown · `at-rule-no-unknown` (warning). Input: `@use "a" as *;` in a `.css` file. Also `@value` (CSS Modules), and Sass or Less in Markdown fences. Expected: a dialect per file or fence. Hits: 53 findings; 10 of 10 sampled are false positives. **Fixed.**

19. **false positive** · CSS · `property-no-unknown` (warning). Input (`.module.css`): `.a { composes: b from "c.css"; }`. Also SCSS map keys (`"danger": (`) in Markdown fences. Hits: 62 findings; 7 of 10 sampled are false positives (3 unsure: IE hacks such as `*zoom`). **Fixed** (IE hacks such as `*zoom` stay reported).

20. **false positive** · SCSS · `no-invalid-position-at-import-rule` (error). Input: `a { b: c; }` / `@import "x";` in a `.scss` file. Sass accepts `@import` anywhere. Hits: 17 findings (jekyll, petclinic, docker, vercel-next.js); 10 of 10 sampled are false positives. **Fixed.**

21. **false positive** · Markdown · `no-missing-space-atx` (warning). Input: `# T`, blank line, `- #20 item`. The line is a list item, not a heading. Hits: 22 findings (react `rust-port-orchestrator-log.md`, Polly CHANGELOG, fastapi test data); 10 of 10 sampled are false positives. **Fixed.**

22. **false positive** · Markdown · `no-empty-links` (warning). Input: `- [Draft]()`. An empty destination is mdBook's draft chapter syntax in `SUMMARY.md`. Hits: 23 findings; 3 of 10 sampled are false positives (the others are real empty links). **Fixed.**

23. **false positive, check the decision** · Python · flake8 `# noqa` comments are not honoured. Inputs: `def f(x=[]):  # noqa: B006` (`mutable-argument-default`), `import os  # noqa: F811` / `import os` (`redeclared-variable`), `getattr(x, "__call__", None)  # noqa: B004` (`hasattr-call`). Hits: fastapi (7 hasattr-call, 1 mutable default), requests (1 redeclared). Decide first whether Sudsy should honour `noqa` (its suppression syntax is in `docs/ai/rules/engine.md`).

24. **false positive** · Python · `no-duplicate-case` (error). Input: `match x:` / `    case 1 if x:` / `        pass` / `    case 1 if not x:` / `        pass`. Guarded cases are not duplicates. Hits: 21 findings (django, black); 7 of 10 sampled are false positives. **Fixed.**

25. **false positive** · Python · `forward-annotation-syntax-error` (error). Input: `def f(a: "int" "str") -> None:`. Python joins implicit string concatenation, so the annotation is `"intstr"`. Hits: 16 findings (black); 10 of 10 sampled are false positives. **Fixed.**

26. **false positive** · `.editorconfig` · `invalid-property-value` (warning). Input: `csharp_style_var_for_built_in_types = true:hint`. The `value:severity` form is valid Roslyn syntax. Hits: 19 findings (MediatR 5 of 10 sampled false positives; the nvm values are real errors). **Fixed.**

27. **false positive** · C# · `no-self-assign` (warning). Input: `var p = new B { T = T };`. The left side is a member of the new object, not a self assignment. Hits: 34 findings in the sweep; 1 of 10 sampled (App-vNext/Polly). Reproduced on a standalone `.cs` file. **Fixed.**

28. **false positive** · Dockerfile · `no-secret-in-env` (warning). Input: `ARG USERNAME=vscode`. A user name is not a secret. Hits: 1 (jekyll `.devcontainer/Dockerfile`). **Fixed.**

29. **false positive** · Python · `undefined-variable` (warning). Input: `x = frozendict()`. `frozendict` is a built-in from Python 3.15 (PEP 814); the default target does not know it. Hits: 2 of 10 sampled (django). The rule has 9,495 findings in the sweep, most of them correct. **Fixed.**

Rules where most sampled findings were false positives: `from-first`, `at-rule-no-unknown`, `no-invalid-position-at-import-rule`, `no-missing-space-atx`, `no-missing-references` (Django and Flask template tags inside attribute values), `copy-from-unknown-stage`, `forward-annotation-syntax-error`, `invalid-syntax` (6 of 10), `no-invalid-position-declaration` (SCSS maps in fences), `invalid-runs-on` (6 of 6, GitHub-hosted labels only; org runner labels are valid, not reproduced standalone), `property-no-unknown`, `no-duplicate-case`, `syntax-error` (7 of 10: templates, Flow, JSONC, Logstash), `hasattr-call` (7 of 8, the `noqa` case). Half-false-positive rules: `function-call-in-default` (FastAPI `Depends` and `Default`), `redeclared-variable`, `yield-outside-function`, `attribute-allowed-values` (template tags), `invalid-property-value`.

### Wider sweep (findings 30 to 45)

The inputs are the smallest found; "not reduced" means the evidence file in `$CARGO_TARGET_DIR/firstuse/evidence/<repo>/` shows it. Prettier's own test inputs (`tests/format`, 7,922 files) are in the counts and include inputs that are invalid on purpose (Flow, decorators, syntax errors): its 3,332 crash entries are not findings of their own.

30. **fixed** (the forked grammar closes the HTML block before the next container match) (meaning of a file lost: refused with exit 2) · Markdown · a list item that starts with an HTML tag, followed by blank lines · `1:1: syntax error`. Input: `- <b>` and three empty lines (`1. <details>` and a bullet item with a continuation and an indented `<img src="x">` the same). Hits: 16 `.md` files (vuejs core, fmt `ChangeLog.md`, jaffle-shop, protovalidate, kotlinx.coroutines 2, nlohmann/json 2, serilog, compose-samples `README.md`: a table row of `<br><img ...></img>` cells, not reduced).
31. **fixed** (the forked grammar reads an escape in a line) · Markdown · link text with an escaped underscore · `[\_a](b.md)` gives `1:1: syntax error` (`[a](b.md)` and `\_a` alone are fine). Hits: pinia (4 typedoc pages: `[\_SubscriptionCallbackMutationBase](...)`).
32. **fixed** (the forked grammar skips escapes when looking for the closing `$`) · Markdown · `$` in text and a `\$` in a link destination · `see [$types](#\$types).` gives `missing latex_span_delimiter`. Hits: sveltejs/kit docs, prettier's tests.
33. **fixed** (a number lexed right after a word stays as written; the sweep ran release builds, which do not run the safety check) · CSS · a number inside a custom property value changes at every format · `a { --x: py0.5 text-0.875em; }` becomes `py00.5 text-00.875em`, then `py000.5`: the value is not the author's after the first format (UnoCSS `--at-apply`). Hits: elk `app/styles/global.css`. Expected: the tokens stay as written.
34. **fixed** (grammar fork: here-string arguments, heredoc operator before the command) · shell · a redirection before the first word of a command · `jq <<<"$j" 'x'` gives `1:12: syntax error`, and `<< EOF cat > f` (a here-document operator before the command) `1:2`. Hits: docker-library postgres and golang `versions.sh`, scrcpy `build_without_gradle.sh` (`.sh` files).
35. **fixed** (a token walk steps over the empty node of a missing token) · C# · an XML documentation comment that is never closed · `class C {` / `    /// <remarks>` / `    void M() { }` / `}` gives `unexpected syntax shape: item without tokens` in `check` and `format`. Hits: serilog `LoggerSinkConfiguration.cs`, PSScriptAnalyzer 2 files.
36. **fixed** (a directive in front of a separator stays in front of it) · C# · the formatted file no longer parses · Newtonsoft.Json `Src/Newtonsoft.Json.Tests/Linq/DynamicTests.cs`: `format` writes a `#if !(NET20 || NET35 || PORTABLE) || NETSTANDARD2_0 || NET6_0_OR_GREATER` after the `,` of an argument (`new JProperty("TimeSpan", TimeSpan.FromDays(1)), #if ...`, line 257), and `format --check` then refuses the file (`Preprocessor directives must appear as the first non-whitespace character on a line`). The release build does not run the safety check. Reduced: `F(` / `a` / `#if !X` / `, c` / `#endif` / `)` (the comma inside the conditional).
37. **fixed** (the identity options are parsed in every dialect) · SQL · identity options in parentheses · `CREATE TABLE a (id INT GENERATED BY DEFAULT AS IDENTITY (START WITH 10000));` gives `1:58: syntax error` (PostgreSQL `IDENTITY (sequence name ... INCREMENT BY 1 ...)` the same). Hits: mybatis `blog-derby-schema.sql` and 2 more, nest drizzle `0000_analytics.sql`.
38. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · SQL templates · `cast({{ column_name }} / 100 as numeric(16,2))` (dbt/Jinja) gives `syntax error`: 13 files of jaffle-shop; sqlfluff's own 311 dialect fixtures are not a finding. Same family as finding 14 (a template is not the language).
39. **fixed** (Helm templates under `templates/` are their own language, `lang-helm`) · YAML templates · Helm charts · `{{- if .Values.x }}` / `a: 1` / `{{- end }}` gives `1:3: unexpected character in a flow collection`; `{{- if .X }}` between list items `bad indentation of a mapping entry`. Hits: 14 files (microservices-demo `helm-chart/templates` 13, argocd-example-apps).
40. **fixed** (read as libyaml does) · YAML · a multi-line single-quoted scalar whose continuation line starts in column 0 · `a:` / `  b: 'x` / `y'` gives `3:1: bad indentation of a quoted scalar line`. Hits: googleapis (4 `cloudfunctions_*.yaml` files, which Google publishes). Decide whether the YAML readers in use accept it (libyaml does); if so the parser is stricter than its users.
41. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · Python 2 sources · `print "x"` gives `1:7: Simple statements must be separated by newlines or semicolons`, also `except X, e` (`Unparenthesized tuple expression`) and `0777` (`Invalid decimal integer literal`). Hits: reddit 57 files, jessfraz/dockerfiles 2. Expected: a message that says Python 2.
42. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · `.config` files read as XML · `-Dx=1` in `maven.config` (also an empty `jvm.config`) gives `1:1: syntax error (and 2 more)`. Hits: mybatis 2, gson 1 (`.mvn/*.config` are Maven option files, not .NET configuration).
43. **fixed** (the file is skipped: foreign dialect, `docs/ai/config/cli.md`) · `.cfg` files read as INI · a Nagios object file: the line `notifications_enabled\t\t0` (a key and a value with no `=`) gives `syntax error`: 4 files in ansible-examples. Expected: a file that is not INI is not touched.
44. **fixed** (XML grammar fork: a document may have no root) · XML · a document with a prolog and a comment but no root element · `<?xml version="1.0" encoding="utf-8"?>` / `<!--` / `     Copyright $YEAR` / `-->` gives `1:1: syntax error`. Hits: `spotless/copyright.xml` of nowinandroid and architecture-samples; `.svg` (nlohmann 2) and reddit (15 `.xml` files, Mako/Jinja markup) are the same family.
45. **fixed** (JSON providers count brackets outside strings when the plain count is over the limit) · Jupyter Notebook · `nesting is deeper than 1000 levels (at byte 396609)` for `05_pet_breeds.ipynb` and `06_multicat.ipynb` of fastbook: the guard counts brackets inside the JSON strings of cell outputs (its scan is language-neutral), so a notebook with a long output of `[` is refused. Expected: the notebook's own JSON depth decides.

Not reduced but listed: Dockerfile with a `RUN [[ "${ARCH}" = "ppc64le" ]] || { ... && \` block (ageron `docker/Dockerfile.gpu`, `63:9: syntax error`; fixed: a command that starts with `[` and continues over lines is shell text); PHP files of ansible-examples with template markup (2); a UTF-16 and an unknown-encoding `.ps1` file refused as not text (PSScriptAnalyzer test files, by design); redis `deps/tre/tests/retest.c` not UTF-8 (by design).

Unstable on a second format after the fixes: 10 files (Rust: next.js 7, react 2, which are the Rust rows of `bugs.md`; C++: nlohmann `tests/src/unit-algorithms.cpp`); every other repository is stable.

## Lint sample verdicts

Method: for each rule with findings, up to 10 findings spread over the rule's list across the repos. Each was read with its source line and the two lines above it (five lines were saved at sweep time, so a verdict needs that much context). Correct, false positive, or unsure. Bundles, minified vendor code and control-flow rules often showed too little context, so they are unsure. Counts are from the summaries; the verdicts are from the samples.

| rule                                                | findings | sampled | correct | false positive | unsure |
| --------------------------------------------------- | -------: | ------: | ------: | -------------: | -----: |
| `undefined-variable`                                |     9495 |      10 |       6 |              2 |      2 |
| `syntax-error`                                      |     1535 |      10 |       2 |              7 |      1 |
| `redeclared-variable`                               |      964 |      10 |       4 |              5 |      1 |
| `no-useless-expression`                             |      740 |      10 |       8 |              2 |      0 |
| `function-call-in-default`                          |      571 |      10 |       5 |              5 |      0 |
| `quote-variable`                                    |      552 |      10 |      10 |              0 |      0 |
| `no-empty-block`                                    |      430 |      10 |       7 |              1 |      2 |
| `no-empty-catch`                                    |      328 |      10 |       8 |              0 |      2 |
| `no-constant-condition`                             |      213 |      10 |      10 |              0 |      0 |
| `require-yield`                                     |      155 |      10 |      10 |              0 |      0 |
| `no-func-assign`                                    |      124 |      10 |       6 |              0 |      4 |
| `no-constant-comparison`                            |      114 |      10 |       9 |              0 |      1 |
| `f-string-missing-placeholders`                     |      101 |      10 |      10 |              0 |      0 |
| `cd-without-exit`                                   |       97 |      10 |      10 |              0 |      0 |
| `from-first`                                        |       87 |      10 |       0 |             10 |      0 |
| `no-control-regex`                                  |       84 |      10 |       8 |              0 |      2 |
| `no-fallthrough`                                    |       83 |      10 |       1 |              0 |      9 |
| `unreachable-code`                                  |       80 |      10 |       1 |              0 |      9 |
| `yield-outside-function`                            |       75 |      10 |       5 |              5 |      0 |
| `invalid-syntax`                                    |       70 |      10 |       2 |              6 |      2 |
| `property-no-unknown`                               |       62 |      10 |       0 |              7 |      3 |
| `percent-format-positional-count-mismatch`          |       56 |      10 |      10 |              0 |      0 |
| `no-self-compare`                                   |       55 |      10 |       7 |              0 |      3 |
| `at-rule-no-unknown`                                |       53 |      10 |       0 |             10 |      0 |
| `return-outside-function`                           |       47 |      10 |       9 |              1 |      0 |
| `quote-command-substitution`                        |       43 |      10 |       8 |              2 |      0 |
| `no-unsafe-finally`                                 |       42 |      10 |      10 |              0 |      0 |
| `attribute-allowed-values`                          |       35 |      10 |       5 |              5 |      0 |
| `no-self-assign`                                    |       34 |      10 |       6 |              1 |      3 |
| `undefined-export`                                  |       32 |      10 |       9 |              0 |      1 |
| `mutable-argument-default`                          |       30 |      10 |       9 |              1 |      0 |
| `no-empty-pattern`                                  |       29 |      10 |      10 |              0 |      0 |
| `redundant-tuple-in-exception-handler`              |       28 |      10 |      10 |              0 |      0 |
| `no-duplicate-keys`                                 |       27 |      10 |      10 |              0 |      0 |
| `copy-from-unknown-stage`                           |       26 |      10 |       0 |             10 |      0 |
| `json-cmd-entrypoint`                               |       25 |      10 |      10 |              0 |      0 |
| `invalid-escape-sequence`                           |       24 |      10 |      10 |              0 |      0 |
| `no-empty-links`                                    |       23 |      10 |       7 |              3 |      0 |
| `no-missing-space-atx`                              |       22 |      10 |       0 |             10 |      0 |
| `no-duplicate-case`                                 |       21 |      10 |       0 |              7 |      3 |
| `no-missing-references`                             |       20 |      10 |       0 |             10 |      0 |
| `no-debugger`                                       |       19 |      10 |       8 |              2 |      0 |
| `invalid-property-value`                            |       19 |      10 |       5 |              5 |      0 |
| `no-broad-catch`                                    |       18 |      10 |      10 |              0 |      0 |
| `no-invalid-position-at-import-rule`                |       17 |      10 |       0 |             10 |      0 |
| `shadowed-variable`                                 |       16 |      10 |      10 |              0 |      0 |
| `no-loss-of-precision`                              |       16 |      10 |      10 |              0 |      0 |
| `forward-annotation-syntax-error`                   |       16 |      10 |       0 |             10 |      0 |
| `no-eval`                                           |       14 |      10 |      10 |              0 |      0 |
| `getter-return`                                     |       13 |      10 |       1 |              0 |      9 |
| `no-sparse-arrays`                                  |       12 |      10 |      10 |              0 |      0 |
| `quote-at-expansion`                                |       11 |      10 |      10 |              0 |      0 |
| `no-compare-neg-zero`                               |       10 |      10 |       8 |              0 |      2 |
| `no-duplicate-id`                                   |        9 |       9 |       5 |              0 |      4 |
| `no-deprecated-attr`                                |        9 |       9 |       9 |              0 |      0 |
| `hasattr-call`                                      |        8 |       8 |       1 |              7 |      0 |
| `pipefail-shell`                                    |        8 |       8 |       8 |              0 |      0 |
| `ineffective-access-modifier`                       |        8 |       8 |       8 |              0 |      0 |
| `type-comparison`                                   |        7 |       7 |       7 |              0 |      0 |
| `assert-false`                                      |        7 |       7 |       7 |              0 |      0 |
| `test-and-or`                                       |        7 |       7 |       7 |              0 |      0 |
| `string-dot-format-missing-arguments`               |        7 |       7 |       0 |              0 |      7 |
| `no-invalid-position-declaration`                   |        7 |       7 |       0 |              7 |      0 |
| `no-import-assign`                                  |        7 |       7 |       7 |              0 |      0 |
| `cached-method`                                     |        6 |       6 |       6 |              0 |      0 |
| `no-misleading-character-class`                     |        6 |       6 |       1 |              1 |      4 |
| `string-dot-format-extra-positional-arguments`      |        6 |       6 |       6 |              0 |      0 |
| `no-regex-spaces`                                   |        6 |       6 |       6 |              0 |      0 |
| `invalid-runs-on`                                   |        6 |       6 |       0 |              6 |      0 |
| `bare-raise-outside-handler`                        |        5 |       5 |       0 |              0 |      5 |
| `no-unexpected-multiline`                           |        5 |       5 |       5 |              0 |      0 |
| `string-dot-format-extra-named-arguments`           |        5 |       5 |       5 |              0 |      0 |
| `no-class-assign`                                   |        4 |       4 |       4 |              0 |      0 |
| `no-dupe-else-if`                                   |        4 |       4 |       3 |              1 |      0 |
| `declaration-block-no-duplicate-custom-properties`  |        4 |       4 |       4 |              0 |      0 |
| `use-isnan`                                         |        4 |       4 |       4 |              0 |      0 |
| `media-feature-name-no-unknown`                     |        3 |       3 |       3 |              0 |      0 |
| `no-shadow-restricted-names`                        |        3 |       3 |       0 |              0 |      3 |
| `no-irregular-whitespace`                           |        3 |       3 |       3 |              0 |      0 |
| `declaration-block-no-shorthand-property-overrides` |        3 |       3 |       3 |              0 |      0 |
| `use-before-define`                                 |        3 |       3 |       0 |              0 |      3 |
| `no-dupe-class-members`                             |        3 |       3 |       0 |              0 |      3 |
| `find-xargs-print0`                                 |        2 |       2 |       0 |              0 |      2 |
| `no-const-assign`                                   |        2 |       2 |       2 |              0 |      0 |
| `empty-title`                                       |        2 |       2 |       2 |              0 |      0 |
| `mixed-regexp-capture-types`                        |        2 |       2 |       2 |              0 |      0 |
| `iterate-ls-output`                                 |        2 |       2 |       2 |              0 |      0 |
| `is-literal`                                        |        2 |       2 |       2 |              0 |      0 |
| `percent-format-extra-named-arguments`              |        2 |       2 |       2 |              0 |      0 |
| `percent-format-missing-argument`                   |        2 |       2 |       2 |              0 |      0 |
| `valid-typeof`                                      |        2 |       2 |       0 |              0 |      2 |
| `inline-comment`                                    |        1 |       1 |       1 |              0 |      0 |
| `no-process`                                        |        1 |       1 |       1 |              0 |      0 |
| `require-default-prop`                              |        1 |       1 |       1 |              0 |      0 |
| `no-secret-in-env`                                  |        1 |       1 |       0 |              1 |      0 |
| `function-linear-gradient-no-nonstandard-direction` |        1 |       1 |       1 |              0 |      0 |
| `doctype-html`                                      |        1 |       1 |       1 |              0 |      0 |
| `no-ls-grep`                                        |        1 |       1 |       1 |              0 |      0 |
| `invalid-expression`                                |        1 |       1 |       1 |              0 |      0 |
| `late-future-import`                                |        1 |       1 |       0 |              0 |      1 |
| `useless-access-modifier`                           |        1 |       1 |       1 |              0 |      0 |
| `no-async-promise-executor`                         |        1 |       1 |       1 |              0 |      0 |
| `trap-expands-now`                                  |        1 |       1 |       1 |              0 |      0 |
| `no-invalid-double-slash-comments`                  |        1 |       1 |       1 |              0 |      0 |
| `no-octal`                                          |        1 |       1 |       1 |              0 |      0 |
| **all 105 rules**                                   |    17008 |     725 |     472 |            160 |     93 |

## Not run

- Meaning change: no reference outputs in this sweep.
- Reduction stopped at a budget for the big inputs (find the partial results in `firstuse/reduced*/`): the 1.1 MB `dist/index.js` and the 79 KB select2 bundle, and the unstable files listed in finding 8.
- Lint verdicts are judged from five lines of context per sample; unsure rows need the full file.
- The Django `location__point__union` sample of `undefined-variable` did not reproduce in a standalone file; it is counted as unsure.
