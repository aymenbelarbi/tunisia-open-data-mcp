# Google Cloud Run

Run the image at Google so that it starts when someone asks and disappears when nobody does. A
monthly allowance covers about 50 hours of work in Paris. Past it, and for data sent out, you
pay.

## Contents

1. [What this is](#what-this-is)
2. [Who it is for](#who-it-is-for)
3. [How it fits together](#how-it-fits-together)
4. [What is free and what is not](#what-is-free-and-what-is-not)
5. [Before you start](#before-you-start)
6. [Create the account](#create-the-account)
7. [Choose a region](#choose-a-region)
8. [Install the tools](#install-the-tools)
9. [Get the image](#get-the-image)
10. [Write the configuration](#write-the-configuration)
11. [Make the tokens](#make-the-tokens)
12. [Deploy](#deploy)
13. [HTTPS and the public name](#https-and-the-public-name)
14. [Check the deployment](#check-the-deployment)
15. [Ask a real question](#ask-a-real-question)
16. [Read the logs](#read-the-logs)
17. [When something goes wrong](#when-something-goes-wrong)
18. [Update](#update)
19. [Roll back](#roll-back)
20. [Data and backups](#data-and-backups)
21. [Security](#security)
22. [Size](#size)
23. [Scaling](#scaling)
24. [Control the cost](#control-the-cost)
25. [Remove everything](#remove-everything)
26. [Sources and review date](#sources-and-review-date)

## What this is

Cloud Run runs a container and gives it an HTTPS address. With *request-based billing* you pay
for the time it answers. Between requests it may be removed. The next one starts it again and
waits a moment longer. The files are in
[`examples/deploy/cloud-run/`](../../../examples/deploy/cloud-run/).

**What was checked, on 2027-01-02.** The files: checked against Google's reference. The image: run here with the settings and limits of these files. A deployment at Google: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You have a Google Cloud account, or a card to open one, and the server is used now and then. It
runs the same image as every other guide, unlike Lambda.

## How it fits together

![An assistant sends its request over HTTPS to the address of the service. Google ends HTTPS and passes the request to the only copy of the server, which it starts when none is running and removes after a quiet time. The server reads its tokens from Secret Manager as a file, and sends its log to Cloud Logging.](../../assets/diagrams/hosting-cloud-run.svg)

## What is free and what is not

Read on 2027-01-02, for 1 processor and 2 GiB:

| Every month | Free | Beyond it |
|---|---|---|
| Time answering | about 50 hours in Paris, Milan or Belgium, 36 in Frankfurt or Doha | about 0.10 USD an hour in Paris, 0.15 in Frankfurt |
| Requests | 2 million | 0.40 USD per million |
| Data sent out from Europe or the Gulf | nothing | 0.12 USD per GiB to Europe, 0.15 to Tunisia |
| Images kept | 0.5 GiB | billed |
| Tokens in Secret Manager | 6 versions | billed |

The allowance is one for all projects on your billing account. Requests that our server refuses
have reached it, and are billed. So is an open event stream, for as long as it is open, which is
why this deployment offers none.

## Before you start

- A payment card. Google asks for it even if you stay inside the allowance.
- Docker and Rust on your computer, to build the image once
  ([what you need](CONTAINER-IMAGE.md#build-it-for-this-machine)).

## Create the account

1. Sign in at [console.cloud.google.com](https://console.cloud.google.com/) and set up billing.
2. Make a project for this server alone, so that its cost and its removal are easy:

   ```sh
   gcloud auth login
   export PROJECT=tn-mcp-$(openssl rand -hex 3)       # project names are unique in the world
   gcloud projects create "$PROJECT"
   gcloud billing accounts list
   gcloud billing projects link "$PROJECT" --billing-account=THE-ID-FROM-THE-LIST
   ```

## Choose a region

```sh
export REGION=europe-west9       # Paris
```

Paris is near and has the lower price. Milan is `europe-west8`, Frankfurt `europe-west3` and Doha
`me-central1`; the last two cost 40 % more. Dammam is open only to customers who pay by invoice.
The region is part of the address, so choose before you hand the address out.

## Install the tools

The `gcloud` command: [install it](https://docs.cloud.google.com/sdk/docs/install), then

```sh
gcloud --version
```

## Get the image

Build for x86, which Cloud Run needs, and push to a registry in your project:

```sh
gcloud services enable artifactregistry.googleapis.com --project "$PROJECT"
gcloud artifacts repositories create tn-mcp --repository-format=docker \
  --location="$REGION" --project "$PROJECT"
gcloud auth configure-docker "$REGION-docker.pkg.dev"

NAME="$REGION-docker.pkg.dev/$PROJECT/tn-mcp/tunisia-open-data-mcp"
./scripts/build-image.sh --build --arch amd64 --only tn-opendata-mcp \
  --image "$NAME" --version first --push
export IMAGE="$NAME@$(docker buildx imagetools inspect "$NAME:first" --format '{{ .Manifest.Digest }}')"
echo "$IMAGE"                    # ends in @sha256: and 64 characters
```

`gcloud run deploy --source` does not work here: Google would build without the compiled
programs.

## Write the configuration

`service.yaml` describes the service, and the script fills in the names. The lines worth knowing:

| In the file | Why |
|---|---|
| `invoker-iam-disabled: "true"` | Google's own check wants a Google token in the header where assistants put ours |
| `maxScale: "1"` | one copy, so one set of limits towards the portals, and a bound on the cost. Google may go above it for a moment |
| `TN_MCP_DRAIN_SECONDS: "8"` | Google stops a copy 10 seconds after asking it to end |
| `TN_MCP_LEGACY_SESSIONS: "0"` | a copy that was removed remembers nobody |
| `timeoutSeconds: 300` | the longest request. Up to 3600 |
| `cpu-throttling: "true"` | request-based billing |

## Make the tokens

The script of the next step makes one, in the file `mcp_tokens` beside it, and stores it in Secret
Manager. The server reads it as a file. To hand out several, write one per line before you
deploy, or later with `TOKENS_FILE`:

```text
laptop=the-first-token
phone=the-second-token
```

## Deploy

```sh
cd examples/deploy/cloud-run
./deploy.sh                      # uses PROJECT, REGION and IMAGE from the steps before
```

It turns on the two services it needs, makes an identity that can read the tokens and nothing
else, stores them and starts the service. At the end:

```text
The address for clients: https://tn-mcp-123456789012.europe-west9.run.app/mcp
```

## HTTPS and the public name

The address has HTTPS from the start. The service also has a second, older form of address, with
letters in place of the number. The server refuses that one, so hand out the one the script
prints.

For a name of your own, see
[Google's page on custom domains](https://docs.cloud.google.com/run/docs/mapping-custom-domains),
then run the script again with `EXTRA_HOSTS=mcp.example.org`.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://tn-mcp-123456789012.europe-west9.run.app --token-file examples/deploy/cloud-run/mcp_tokens
```

Every line starts with `ok`, and the last one says so:

```text
ok    GET /healthz without a token: 200 in 0.01 s
ok    no token is refused: 401
ok    another name in Host gets no answer: 403
ok    tools/list: 20 tools
…
Everything asked for works.
```

Google keeps some paths that end in `z` for itself. If `/healthz` gives a 404 from Google, the
check writes `note` and goes on. The server is well when `/mcp` answers.

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://tn-mcp-123456789012.europe-west9.run.app/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

## Read the logs

```sh
gcloud run services logs read tn-mcp --region "$REGION" --project "$PROJECT" --limit 50
```

The address in each line is Google's proxy and not the client. To see who asked, look at the
label of the token.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| 401 or 403 with a page by Google | Google's own check is on | your organisation forbids public services. Look for `invoker-iam-disabled` in the error |
| 403 in JSON, by the server | the other form of the address | use the one the script printed, or add it with `EXTRA_HOSTS` |
| `Image … not found` | another region in the name, or no digest | `echo "$IMAGE"` |
| the start fails and the log speaks of `exec format` | an image for Arm | build with `--arch amd64` |
| 504 | the request took longer than `timeoutSeconds` | raise it in `service.yaml` |
| `readable by other users` in the log | Google mounts the file that way | nothing. Nobody else is in the container |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Build and push under a new version name, set `IMAGE` to its digest, and run `deploy.sh`. Google
starts the new copy, sends it requests when it is ready, and ends the old one.

**New tokens:** write the whole list, old ones that stay included, into a file, and run
`TOKENS_FILE=that-file ./deploy.sh`.

## Roll back

```sh
gcloud run revisions list --service tn-mcp --region "$REGION" --project "$PROJECT"
gcloud run services update-traffic tn-mcp --to-revisions NAME-FROM-THE-LIST=100 \
  --region "$REGION" --project "$PROJECT"
```

An old revision also has the old tokens. The next `deploy.sh` goes back to the newest.

## Data and backups

Nothing is stored in the service. The tokens are in Secret Manager and in your `mcp_tokens`. The
statistics server would read its catalogue again at each start, and is better placed on a machine
of its own.

## Security

- The address is public, and the token is the lock.
- The service has its own identity. It cannot reach anything else in your project.
- Tokens are mounted as a file, and are not visible in the settings of the service.
- A digest in `IMAGE` means that nobody can change what runs by moving a tag.

## Size

1 processor and 2 GiB. Two documents at once then fit. With 1 GiB set
`TN_MCP_MAX_IN_FLIGHT` low and expect the largest files to fail. Memory used by `/tmp` counts too,
and this server writes nothing there.

## Scaling

One copy takes 40 requests at once, more than the portals accept from one address. Before you
raise `maxScale`, remember that each copy keeps its own limits towards the portals.

`minScale: "1"` keeps one copy ready. You then also pay for the quiet time, at a lower rate.

## Control the cost

- Make a **spend cap** in the billing console: a budget of the kind that enforces, for this
  project and Cloud Run. When it is reached, Google pauses the service until the month ends. It
  counts cost before the free allowance is taken off, so take about 10 USD. A cap of 1 USD could
  stop a service that costs nothing.
- The cap acts after a delay, and what runs over is billed. Whether it covers data sent out is not
  stated on Google's page.
- An ordinary budget only sends a mail.

## Remove everything

If the project holds nothing else, one command ends everything, the images and tokens too:

```sh
gcloud projects delete "$PROJECT"
```

Otherwise:

```sh
gcloud run services delete tn-mcp --region "$REGION" --project "$PROJECT"
gcloud secrets delete tn-mcp-tokens --project "$PROJECT"
gcloud artifacts repositories delete tn-mcp --location "$REGION" --project "$PROJECT"
gcloud iam service-accounts delete "tn-mcp-run@$PROJECT.iam.gserviceaccount.com" --project "$PROJECT"
```

## Sources and review date

- [Cloud Run prices](https://cloud.google.com/run/pricing)
- [Prices of data sent out](https://cloud.google.com/vpc/network-pricing)
- [Spend caps](https://docs.cloud.google.com/billing/docs/how-to/budgets-spend-caps)
- [Health checks](https://docs.cloud.google.com/run/docs/configuring/healthchecks)
- [Request timeout](https://docs.cloud.google.com/run/docs/configuring/request-timeout)
- [Public services](https://docs.cloud.google.com/run/docs/authenticating/public)

Last reviewed on 2027-01-02. On that day the image ran with the settings and limits of
`service.yaml` on a local machine. Nothing was deployed at Google.
