# Time tracker

Project for the course M7011E Design of Dynamic Web Systems at Luleå University of Technology.

## About the project

The idea of the app is for you to be able to track the time you spend doing various activities. You can create groups with your friends, define shared activities, and see your friends' activity and how it compares against yours.

The course focuses on building dynamic web systems with a workflow and technologies similar to what you'd see in a production environment. This includes topics like devops, Kubernetes, microservice-based architecture, load testing, and monitoring.

The app was at one point in time hosted at https://group-1-m7011e-ltu.se/. Note that this URL is expected to be re-used for future projects not affiliated with us, and this document might not be updated to reflect this. Below is a video of what the running app looked like:

TODO: video demo

## Development and deployment overview

The app is intended to be deployed to a Kubernetes cluster. The course cluster is K3s, though other distributions should work as well[^k3s]. Much of the app is captured declaratively in Git, though not all of it: some assumptions are still made about the environment such as a set up cluster, storage classes, certificates and of course secrets. A possible future step would be increasing this scope even further, perhaps using tools like Terraform. ArgoCD with an app-of-apps approach is used to handle rollout.

[^k3s]: This has not been verified.

### CI

This project uses a [CI pipeline](.github/workflows/ci.yaml) for all backend services. This CI is not strictly enforced (e.g. pushing to `main` with failed CI is possible), which was deemed a reasonable tradeoff considering the small team (3 people) and the timeframe of the course.

For each [service](services/) (residing in the same Cargo workspace):
- It is verified to be formatted according to a [custom configuration](rustfmt.toml)[^rustfmt].
- It is compiled and linted using a [very strict lint set](Cargo.toml) and [custom configuration](clippy.toml). CI fails on any warning.
- Documentation is checked and built, including for private items (linter requires documentation to exist for every symbol).
- Unit tests and documentation tests are run.

[^rustfmt]: Although much Rustfmt configuration is locked behind the nightly toolchain, while this project uses stable.

There is currently not any CI for the frontend or other systems.

### CD

On each push—but only if CI passes—images are [built and deployed](https://github.com/arvid-persson1?tab=packages&repo_name=m7011e-project) for the frontend and each of the services to GHCR. Pushes to non-main branches are treated as development images while those to main are production images (tagged `latest`). [Argo](gitops/root-app.yaml) watches changes to these and triggers a rollout. Images are built by GitHub runners using Docker, then K3s uses containerd as its runtime.

### Helm

[Reusable Helm charts](charts/) are declared for common services, such as a PostgreSQL database. These charts are designed to be very explicit and highly flexibile, tying into the goal of declarative state in Git. [Application declarations](gitops/applications/) and [configuration](gitops/manifests/) includes the relevant charts.

## Architectural and technical overview

<details>
  <summary>Click to show</summary>
  
  ### Context view

  ![Context view](media/context.svg)

  ### Container view

  ![Container view](media/containers.svg)
  
  ### Technical

  ![Technical](media/technical.svg)
</details>

TODO: section on ingress, if it's worth covering. where to put?

### Frontend

The frontend uses Svelte. TODO

### Keycloak

Keycloak is used for authentication and used as the source of truth for user accounts, although it only actually stores a user id, login information and a username per user (see the user service). A single dedicated database pod is shared between all Keycloak pods, avoiding issues with sharding while maintaining reasonably high availability. The frontend and each of the services are registered as their own clients in the same realm.

OIDC is the protocol used for all operations and tokens are JWT's.

### Services

All microservices are Rust servers built on the Rocket web framework. Rocket sanitizes user inputs by default, protecting against XSS vulnerabilities. All replicas of any given service talk to a shared PostgreSQL database, with SQLx as the database driver, conforming to the "database-per-service" pattern.

Services communicate between each other and the frontend using HTTPS. They all expose CRUD REST APis, with proper usage of HTTP methods and status codes. JSON is the state transfer format. They include OpenAPI documentation and serve Swagger UI. CORS is configured for all services.

SQLx handles database migrations declaratively in Git, and embeds hashes of each file in the binary to never rerun old steps. It checks all queries the service can perform (syntax and type correctness) at compile time, the results of which are also stored in Git to be used offline, appropriate for the builders. Naturally, prepared statements are used to avoid SQL injection vulnerabilities.

Services reside in a single _workspace_, as defined by the Cargo package manager, allowing reuse of incremental builds, dependencies and unified version management.

A [small in-house authentication library](common/auth/)—also residing in the workspace—implements authentication logic used by services, requiring them to only annotate functions that should require authentication and allowing them to directly interact with claims such as `sub`. It is essentially a wrapper around a key discovery process and an automatically-refreshing cache. Note that the library specifically does _not_ implement security features itself: it only packages existing solutions into an easily-consumed format.

#### User service

The user service serves two purposes:
- It "attaches" information to user profiles by modelling relations with keycloak identity (`sub`) as "foreign" primary key. This includes information like profile pictures, which Keycloak is not meant to handle.
- It manages groups and their operations. This includes creation, invitation, member management and roles.

The decision to have group logic reside in the user service is primarily because of the tight logical coupling between users and groups as concepts, and since nearly every endpoint returning group data also needs to return some user data (e.g. member list), and introducing a service split here would introduce more latency and failure cases (loss of ACID) than the separation could justify.

When a user is invited to a group, an authorized member of the group creates an invite link which may then be shared. A user visiting this link can preview the group and choose whether they want to join. Invites are strictly single-use. The identity of the creator and consumer, as well as the time of consumption, is persisted.

#### Activity service

The activity service defines _tasks_ for groups: a kind of activity one can perform, e.g. "studying", as well as tracking sessions (time spent) on those tasks, and exposing convenient views of this data. The activity service queries the user service for authorization questions, such as determining whether a user is authorized to create a task in a given group.

TImezones are ignored for all purposes.

## Running the project

The application is built to run on a cluster, and as mentioned in the introduction not all context is captured in Git. As such, a significant amount of manual setup is required to run the full application, not described here. That being said, many parts of the application could be run locally.

### Prerequisites

- A modern version of the [stable Rust toolchain](https://rust-lang.org/tools/install/) and the [Cargo package manager](https://doc.rust-lang.org/cargo/getting-started/installation.html). Exact minimum supported Rust or Cargo version has not been determined, although it has been verified to work with both at version 1.100. Alternatively:
  - [Docker](https://docs.docker.com/engine/install/) to build images locally, automatically pulling in necessary dependencies.
  - Download one of the [prebuilt images](https://github.com/arvid-persson1?tab=packages&repo_name=m7011e-project) and a container runtime such as containerd.
- For services that use it, a local [PostgreSQL](https://www.postgresql.org/download/) database or a ready URL to one; in either case the environment variable `DATABASE_URL` should be set in the service's context.
- For components that use authentication, a [Keycloak](https://www.keycloak.org/downloads) server and the environment variable `KEYCLOAK_ISSUER_URL` set in the context of the process.

### Start the frontend

TODO: instructions

Naturally the frontend will largely be nonfunctional without the backend services running.

### Start a service

`cargo run --package SERVICE`, where `SERVICE` is the name of the service to run, e.g. `user-service`. Add `--release` to build using the Release profile, including more optimizations, less debugging information and LTO at the cost of significantly increased build time. The [Dockerfile](Dockerfile) can also be used instead with appropriate build commands and the `SERVICE` argument set.

`cargo test --package SERVICE` runs the service's tests, and `cargo test --doc --package PACKAGE` runs documentation tests for `PACKAGE` (service or otherwise) if it has any.

### Documentation

To build documentation for a package, use `cargo doc --package PACKAGE`. Add `--document-private-items` to also show and document non-public symbols and `--no-deps` to _not_ document dependencies, significantly improving build time and output size but possibly leaving broken links.

While the app is live, Swagger UI is available. Consult package documentation for the URL to this. To view OpenAPI documentation, start any service and fetch `openapi.json`. See package documentation for the path to this file.

## Security

This project does not conform to any particular security standard, but attempts to employ strong security measures and hardening. This section aims to highlight both strengths and possible improvements not yet implemented.

### Secrets

Sealed secrets is used to [store secrets encrypted in Git](gitops/manifests/sealed-secrets/). This is not so much a security feature as it is part of the declarative state. The main benefits are disaster recovery, unification, and leaving an audit trail. It allows creation of secrets without needing admin access to the live cluster. Although key renewal is not set up, this would also ease that process.

Secrets are decrypted on-demand automatically by the controller using the private key which is managed by the cluster.

### Service runtime

Services run inside images built on Google's distroless images, meaning among other things tools like `curl` are unavailable, no shell exists and no package manager. The serrvice binary itself runs as a non-root user and with minimal permissions. This exposes a minimal attack surface. The system dependencies—OpenSSL certificates, libssl, and libcrypto—are copied over from an earlier build step built on a compatible image where they have been installed through apt.

### Postgres

The Postgres process runs as non-root inside its container, without access to privilege escalation and with all kernel capabilities dropped. The password is pulled from a sealed secret. A headless service is backed by a face such that Postgres does not listen on public interfaces; however, any pod within the cluster can (attempt to) connect to it, and it can reach other units.

Audit logging through explicit log tables are implemented only for the user service and on the branch `audit_logs`, though not yet merged into `main` and as such not live in the cluster. These logs cover updates to groups (names and images) as well as to members in groups (role and membership status, e.g. kicking a member). Tools like pgaudit are not used. There is also no functionality to export the logs or general user data without direct database access, violating GDPR data portability.

AppArmor profile being `Unconfined` is a patch suggested by course administrators due to a quirk with the VM setup and could (and should) likely be removed without any issues in a different environment. It might also be possible to set `readOnlyRootFilesystem` and unset `automountServiceAccountToken` with only minor modifications, although this hasn't been tried. This came down purely to a matter of time constraints. The current initialization step uses a temporary period of higher privilege to set up some mounts and permissions: there is likely a way to restrict this access further, although it should be noted that this attack surface only exists when a new database is created, not during "runtime".

Fine-grained database level controls such as RLS and column-level privileges are unnecessary due to the single-logical tenant model (that being the corresponding service).

On the note of data integrity, no backup system is implemented and the current setup makes it very easy to leave it in a state where old data is pruned entirely. This was considered acceptable for this school project without any real data. Additionally, the database schemas as currently implemented do not have strict data validation checks, rather leaving validation work to the backend services (which would be doing that work in any case). This was also the result of time constraints.

### Keycloak

All authentication in the app is handled by Keycloak. Hardening is implemented by disabling unnecessary and legacy features such as implicit flow and direct grant, as well as restricting access as much as possible. Tokens are scoped by audience and backend services validate it. Services are authenticated as their own clients instead of storing long-lived static secrets when they need to comminucate between each other. The master realm is not used for application purposes.

For development reasons, the admin console is left publicly reachable at https://auth.group-1-m7011e-ltu.se/ (note again that this URL may be repurposed in the future), though it naturally still requires logging in as an admin user. The initial bootstrap `admin` account is used and no MFA is enforced for it. Unused provided clients and accounts are deleted.

Backends may cache values like Keycloak public keys, but only conforming to directives given by the Keycloak deployment itself. Other security features, such as password rules, are left as Keycloak defaults.

Keycloak is run as non-root using proper `start` mode (as opposed to `start-dev`), denying certain less secure but common quick-and-easy flows.

### Data privacy

The data collected per user consists of the login credentials (managed by Keycloak), profile picture, as well as non-personal activity and group data (time spent in tasks, group membership, etc.). The frontend does not use any analytics, telemetry, or tracking. All data is entirely self-hosted, and no data is sold or shared with any external parties.

Users are only ever soft-deleted. On the `audit_logs` branch, logs pertaining to a deleted user are anonymized, retaining the event but wiping who performed them and any associated user data. Proof is kept that the user as deleted but their data is unrecoverable. This conforms with both GDPR accountability and right of erasure.

### Argo

The setup uses the [app-of-apps](gitops/root-app.yaml) pattern to automatically manage discovery of new applications. This is an operational hazard as anyone who can push to the `gitops/` directory has some access to the cluster: this must therefore be considered a privileged boundary. For a non-school project, some form of Git protection would be imposed such as restricting push access to the main branch, requiring reviews on pull requests and disabling force pushes, by-path access control (CODEOWNERS), etc. As it stands, all team members (and only these) have full access to creating, modifying or deleting any file in the repository. Git by nature provides audit logging for changes to repository files. Git security, in general, is a topic not exercised in this project.

Similar to Keycloak, the default `admin` account is enabled and used.

### RBAC

The app doesn't have a concept of "friends" as some similar platforms do. Rather, a user is allowed to view another if they share at least one group. This entails being able to see their username and profile picture, and any activity they have only from said shared group(s).

Members in groups have roles. The creator of a group is assigned as its owner, a role which is implicitly above all others. Roles are modelled in a strictly hierarchical system, with the current order being `owner > admin > member`. Actions in a group are gated by a minimal role required to perform them (`member` if unspecified). For example, only admins can invite people to a group, and only the owner can delete it. The architecture allows for creation of more roles and transfer of ownership, although endpoints to perform these actions do not currently exist. Operations like changing a user's role and kicking them from the group can only target users of roles below the executor's.

Fine-grained permission control, like what some other apps have, was considered overkill for this project: groups are intended to be small (although no limit is actually enforced) and the number of possible actions within a group is small. For the same reason, the decision that a user has exactly one role seemed appropriate.

### Zero-trust and data validation

Zero-trust architecture is implemented: every endpoint[^health] first authenticates the request through Keycloak, returning HTTP 403 Forbidden and not performing any requested write action on authentication failure. Then the endpoint verifies that the user making the request is authorized to perform the action, otherwise failing in the same way. Authorization, when required, reaches out to the user service which holds the information about group membership and roles. Such results from the user service are specifically never cached to avoid problematic situations concerning for example a user just kicked from a group, even though this results in degradation of function if the user service is unavailable.

[^health]: With the exception of health and readyness checks.

Communication between services is handled the same way, with a service being considered its own user (see section on Keycloak).

Most of the current endpoints do not require any non-trivial amount of data validation, so this is never properly demonstrated. Examples of trivial checks in the app are the endpoints to set a group's name limiting the length of the name, or the one to get activity in a group within a timespan limiting the size of the span to avoid DoS-style attacks. The exception to this, where stricter validation _should_ have been implemented, is in the image-handling endpoints. While these do limit the size of the body (image data) and check that the content type is one of an allowed set, they do not validate that the data is a valid image of that format[^report]. This is not a security risk, although it should be considered a bug that a user can upload an image which would not render properly.

[^report]: A production-grade system would also want to have a report system and some form of censorship of submitted image and text data.

### Network communications and certificates

The app is served on HTTPS. The certificate is signed by Let's Encrypt and automatically managed and renewed by cert-manager. TLS terminates at the ingress (Traefik), after which mTLS built on Linkerd is used for communications between Traefik and frontend/backend, as well as inter-service communcation. This is done through sidecars, affecting all meshed pods, and is completely transparent to application code. Services and Keycloak use native PostgreSQL TLS with certificate verification for communicating with their respective databases.

Time constraints did not allow us to set up network policies for all components. [The one for Keycloak](charts/keycloak/templates/networkpolicy.yaml) may serve as a demonstration, restricting traffic to strictly that to and from whitelisted ingress/egress patterns.

Neither rate limiting nor any form of replay protection mechanisms have been implemented.
