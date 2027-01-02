# AWS Lambda

Run the server at Amazon and pay for computing only while it answers. A monthly allowance covers
about 55 hours of work. What you give up is the event stream and sessions, which most clients do
not need.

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

Lambda runs a program when a request comes, and bills the time it works. This is the product
AWS calls *event functions*. They expect an event, not an HTTP request, so a small program by AWS,
the Lambda Web Adapter, stands in front and translates. A *Function URL* gives the function an
HTTPS address. The files are in
[`examples/deploy/aws-lambda/`](../../../examples/deploy/aws-lambda/).

Lambda *MicroVMs* are another product, billed while they run whether used or not. *Web functions*
run only Node.js and Python. Neither suits this server.

**What was checked, on 2027-01-02.** The files: checked. The image: run here in Amazon's emulator, which does not stream. A deployment at AWS: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You have an AWS account or do not mind opening one, the server is used now and then, and a second
or two of delay after a quiet time is fine. If you want it on all day, a
[small machine](DOCKER-COMPOSE.md) is simpler.

## How it fits together

![An assistant sends a request to the Function URL. Lambda starts a copy of the function, or uses one that is awake. In it the Lambda Web Adapter turns the invocation into an HTTP request to the program on port 8080, and streams the answer back. Each copy serves one request at a time, so several requests at once mean several copies, and none remembers a session.](../../assets/diagrams/hosting-lambda.svg)

## What is free and what is not

Read on 2027-01-02:

| Every month | Free | Beyond it, in N. Virginia |
|---|---|---|
| Requests | 1 million | 0.20 USD per million |
| Time with 2 GB of memory, on Arm | 200,000 seconds, about 55 hours | 0.0000267 USD a second |
| Data to the internet, all AWS services together | 100 GB | billed |
| Log data | 5 GB | 0.50 USD per GB |

Other regions have other prices. The allowance does not end, but the account can:

- **Free plan.** AWS cannot charge you. The account closes after six months, or when its credits
  are used up. That is enough to try this, not to keep it.
- **Paid plan.** Needed for anything lasting. What passes the allowance is billed.

A request with a wrong token also wakes the function and counts.

## Before you start

- A computer with Python 3, for the deployment.
- A program for Linux on Arm: from a release archive, or built
  ([how](CONTAINER-IMAGE.md#build-it-for-both-architectures)). Lambda takes the program itself
  here, so you need neither Docker nor a registry.
- A payment card for the sign-up.

## Create the account

Open an account at [aws.amazon.com](https://aws.amazon.com/) and choose its plan, as above. Then
make a user for your own work, rather than using the account's first login, and sign in from the
terminal with the
[AWS command line](https://docs.aws.amazon.com/cli/latest/userguide/getting-started-install.html):

```sh
aws login
aws sts get-caller-identity      # prints your account's number
```

## Choose a region

New accounts get a region from AWS by country. For Tunisia it is Stockholm, `eu-north-1`. Older
accounts choose: Paris, `eu-west-3`, and Milan, `eu-south-1`, are nearer.

```sh
export AWS_REGION=eu-north-1
```

## Install the tools

The SAM command, which turns a template into running parts:

```sh
python3 -m venv ~/sam && . ~/sam/bin/activate
pip install aws-sam-cli==1.176.0
sam --version
```

## Get the image

From a release, unpack the archive for `aarch64-unknown-linux-musl`. From the source, in a clone of
this repository:

```sh
./scripts/build-image.sh --build --arch arm64 --only tn-opendata-mcp --stage-only
file oci/arm64/tn-opendata-mcp    # must say: ARM aarch64, statically linked
```

For an x86 program, set `ARCHITECTURE=x86_64` in the steps below. It costs a quarter more.

## Write the configuration

`template.yaml` holds everything. These are the lines worth knowing:

| In the template | Why |
|---|---|
| `AuthType: NONE` | AWS's own check wants a signature that assistants cannot make. The server checks the token itself |
| `InvokeMode: RESPONSE_STREAM`, and `AWS_LWA_INVOKE_MODE=response_stream` | the two must agree, or answers arrive broken |
| `AWS_LWA_READINESS_CHECK_PATH=/readyz` | the adapter waits until the server is ready |
| `TN_MCP_BIND=127.0.0.1:8080` | only the adapter reaches the server |
| `TN_MCP_LEGACY_SESSIONS=0` | two requests of one client may reach two copies, which share nothing |
| the log group | keeps logs for 14 days. Lambda's own would keep them for ever |

There is no VPC: a Function URL cannot stream from inside one. To change a size, set
`PARAMETERS`, for example `PARAMETERS="MemorySize=3008 Timeout=180"`.

## Make the tokens

The script of the next step makes one, in the file `token` beside it. Only you can read the file,
and Git ignores it. To use your own, put it there first:

```sh
(umask 077; openssl rand -hex 32 > examples/deploy/aws-lambda/token)
```

Several tokens go on one line, with commas and labels: `laptop=…,phone=…`.

Lambda keeps the token among the function's settings. Anyone who may read those in your account
can see it. AWS's Secrets Manager costs 0.40 USD a month and does not change that.

## Deploy

```sh
cd examples/deploy/aws-lambda
./deploy.sh ../../../oci/arm64/tn-opendata-mcp
```

It deploys twice. AWS chooses the address in the first pass, and the server must know its own
name, which the second pass tells it. At the end:

```text
The address for clients: https://….lambda-url.eu-north-1.on.aws/mcp
```

## HTTPS and the public name

The address has HTTPS from the start, and its name is what `TN_MCP_ALLOWED_HOSTS` holds. It
stays the same until you remove the function.

For a name of your own, AWS's way is its CloudFront service in front. Send it the setting
`AllViewerExceptHostHeader`, and leave `TN_MCP_ALLOWED_HOSTS` as it is, because the function then
still sees its own name. This was not tried.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://YOUR-ID.lambda-url.eu-north-1.on.aws --token-file examples/deploy/aws-lambda/token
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

With sessions off, the line about the event stream says `405`, and that is right.

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://YOUR-ID.lambda-url.eu-north-1.on.aws/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

## Read the logs

```sh
sam logs --stack-name tunisia-open-data-mcp --tail
```

`remote mode listening` appears each time a copy starts. Lines with `REPORT` are Lambda's own and
say how long a request took and how much memory it needed.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| 403 on `/mcp` and also on `/healthz` | AWS refuses, before the server | the function's two public permissions are missing. Run `deploy.sh` again |
| 403 on `/mcp` alone | the name | run `deploy.sh` again: it sets the name in its second pass |
| `UnreservedConcurrentExecution below its minimum` | `Concurrency` is set, and the account is new | leave it at 0 |
| `MemorySize … must be less than` | a new account gets less memory | `PARAMETERS="MemorySize=1024"`, and expect large documents to fail |
| 502 | the program does not start, or is for the other architecture | the logs |
| an answer is cut after 120 seconds | `Timeout` | raise it. 1,800 is the most, and every second is billed |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Build the new program and run `deploy.sh` again. Lambda changes over without a gap. To change the
token, replace the file `token` and do the same: the old one stops with the new copies.

## Roll back

Run `deploy.sh` with the previous program. If an update fails half-way, AWS itself goes back to
what ran before.

## Data and backups

Nothing is stored: each copy starts empty. Keep the file `token`. The statistics server works
too, but reads its catalogue again at every cold start, so it is better placed elsewhere.

## Security

- The address is public, and the token is the only lock. Use 32 random bytes, as the script does.
- The function's role can write its own log and nothing else.
- The token is never on a command line: the script hands it over in a file only you can read, and
  deletes it.
- The adapter is a layer from AWS's own account, fixed to version 30.
- A Free-plan account is, in AWS's words, for evaluation and not for sensitive data.

## Size

2,048 MB. That covers the server, one document at 512 MiB, and the processor share that comes with
memory. One copy handles one request at a time, so two documents never meet in one copy unless a
single question reads two.

## Scaling

Lambda adds copies on its own, one for each request in progress, up to your account's limit. The
portals' limits are then held by each copy and not by all together, so keep the number small:
`Concurrency=2` allows two copies. New accounts often cannot set it.

## Control the cost

- On a Paid plan of the newer kind, set a **spend limit**. The lowest is 20 USD. When it is
  reached, AWS pauses everything in the project, and deletes its data 90 days later.
- On an older account there is no such limit. Make a budget that sends a mail, and set
  `Concurrency`. Two copies busy all month would cost about 133 USD at 2 GB.
- Look at the bill after the first week.

## Remove everything

```sh
sam delete --stack-name tunisia-open-data-mcp
```

This removes the function, its address, its permissions, its role and its log. SAM also made a
storage bucket for uploads, in a stack named `aws-sam-cli-managed-default`. If you use SAM for
nothing else, empty the bucket in the console and delete that stack. Then delete the files `token`
and `package/`.

## Sources and review date

- [Lambda prices](https://aws.amazon.com/lambda/pricing/)
- [Free and paid plans](https://docs.aws.amazon.com/awsaccountbilling/latest/aboutv2/free-tier-plans.html)
- [Spend limits](https://docs.aws.amazon.com/accounts/latest/reference/create-spend-limit.html)
- [Lambda Web Adapter](https://aws.github.io/aws-lambda-web-adapter/)
- [Function URLs](https://docs.aws.amazon.com/lambda/latest/dg/urls-configuration.html)
- [Streamed answers](https://docs.aws.amazon.com/lambda/latest/dg/configuration-response-streaming.html)

Last reviewed on 2027-01-02. On that day the template passed `sam validate --lint`, and the
program with the adapter answered Function URL events in Amazon's emulator. The emulator does not
stream, and nothing was deployed at AWS.
