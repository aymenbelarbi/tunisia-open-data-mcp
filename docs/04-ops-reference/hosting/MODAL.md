# Modal

Run the image at Modal, which gives every account 30 USD of computing a month. It starts when
someone asks. The first request after a quiet minute is refused with 503 while it starts, so this
suits a client that tries again.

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

**Treat this guide as a trial.** Nobody has yet followed it to the end at Modal, so this project does
not recommend Modal for a server that others depend on. [What was tested](README.md#what-was-tested)
shows which guides were run.

Modal runs containers on demand. It offers three forms:

| Form | For this server |
|---|---|
| **Modal Server** | This guide uses it. The image runs as it is, with many requests at once, and by Modal's pages answers pass straight through |
| Web function | By Modal's pages it works too, with Python in the image to start the program. An answer that takes over 150 seconds becomes a redirect, which clients may not follow. Modal also keeps what was sent, the token too, for up to 7 days. [`web_function.py`](../../../examples/deploy/modal/web_function.py) shows it |
| `@modal.sessioned` | No. It keeps a client on one container with a second, changing token in a header of its own, and assistants cannot send that |

The files are in [`examples/deploy/modal/`](../../../examples/deploy/modal/).

**What was checked, on 2027-01-02.** The files: checked against Modal's command. The image: run here with the settings and limits of these files. A deployment at Modal: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You use Modal already, or want to try the server without a machine and can live with a failed
first request. With `ALWAYS_ON=1` that does not happen, and a part of the credits is spent every
day.

## How it fits together

![An assistant sends its request to the address of the Modal Server. When a container is running, Modal passes the request to the program in it. When none is running, Modal answers 503 at once and starts one, and the assistant has to ask again a few seconds later. A container that is always on avoids the 503 and is billed day and night.](../../assets/diagrams/hosting-modal.svg)

## What is free and what is not

Read on 2027-01-02, for the Starter plan:

| Every month | Included | Beyond it |
|---|---|---|
| Computing | 30 USD of credits | billed to your card |
| Data sent out | 1 TiB | 0.04 USD per GiB |

One container that never stops uses about 10 USD of credits a month with 1 GiB reserved, and about
16 with 2 GiB. Credits are not a limit: after them the card is charged, unless you set a limit
yourself ([below](#control-the-cost)).

## Before you start

- A payment card. Modal refuses prepaid and virtual cards.
- An image for x86 in a registry that Modal can read without a password
  ([how](CONTAINER-IMAGE.md#put-it-into-a-registry)).
- A computer with Python 3.11 or later, for the `modal` command.

## Create the account

Sign up at [modal.com](https://modal.com/) and add the card. **Set the limits of
[Control the cost](#control-the-cost) now,** before anything runs: any stranger who finds the
address starts a container, even if the server then refuses them.

## Choose a region

`REGION` says where Modal takes requests in, and becomes part of the address. The nearest is
`eu-west`, which the script uses. Where the container itself runs is Modal's choice; choosing
that costs 1.15 to 1.75 times the price.

## Install the tools

```sh
python3 -m venv ~/modal && . ~/modal/bin/activate
pip install modal==1.7.1
modal setup                      # opens a browser to sign in
```

## Get the image

Build, push and note the digest, as in
[Put it into a registry](CONTAINER-IMAGE.md#put-it-into-a-registry). At GitHub, make the package
public. Then:

```sh
export IMAGE=ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp@sha256:THE-DIGEST
```

## Write the configuration

Everything is in `deploy.sh`, and these settings can be changed from outside:

| Setting | Meaning |
|---|---|
| `APP` | the app's name, `tn-mcp`. Part of the address |
| `PROGRAM` | the program, `tn-opendata-mcp` |
| `REGION` | see above |
| `ALWAYS_ON=1` | keep one container running |

Modal calls what the script does with the door `--unauthenticated`. It means Modal's own check,
which would want a Modal token where assistants put ours. The server's check stays.

## Make the tokens

The script makes one the first time, in `token.env` beside it, and gives it to Modal as a secret.
To hand out several, edit the file, with commas and labels, and run the script again:

```text
TN_MCP_TOKEN=laptop=the-first-token,phone=the-second-token
```

## Deploy

```sh
cd examples/deploy/modal
./deploy.sh
```

It deploys twice, because the server must know its own name and Modal chooses it. At the end it
prints the address for clients, which ends in `.modal.direct/mcp`.

## HTTPS and the public name

HTTPS comes with the address. A name of your own is not part of the Starter plan. The address
changes if you change the app's name, the region or your workspace.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://THE-NAME-IT-PRINTED --token-file examples/deploy/modal/token.env --wait 60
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

`--wait 60` asks until the container is up, so that the 503 of a cold start does not count.

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://THE-NAME-IT-PRINTED/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

If the assistant says that the server cannot be reached, it met the 503. Ask it to connect again,
or deploy with `ALWAYS_ON=1`.

## Read the logs

```sh
modal app logs tn-mcp            # the last 100 lines
modal app logs tn-mcp -f         # follow
```

The Starter plan keeps logs for one day.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| 503 | no container is running | ask again in a few seconds, or `ALWAYS_ON=1` |
| 403 in JSON | Modal passes on another name than the public one | the log says which name was refused. Please [report it](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues): Modal's pages do not say which name a server gets |
| a new token is refused | running containers keep the old one | `modal app rollover tn-mcp`, which the script does |
| the image cannot be read | it is private, or the name has no registry in it | make it public, and write `ghcr.io/…` in full |
| everything stops | a budget was reached | Modal's Usage & Billing page |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Push the new image, set `IMAGE` to its digest and run `deploy.sh`. If nothing in the settings
changed, Modal does nothing, which is why the script also rolls the containers over.

## Roll back

The Starter plan has no rollback. Write down each digest you deploy, and deploy the old one
again.

## Data and backups

Nothing is stored. Keep `token.env`. The statistics server would read its catalogue at every
start.

## Security

- **Modal runs every container as root,** whatever the image says. The program needs no such
  rights. It is a limit of the platform.
- The token is in Modal's secret store and not in the settings or a command line.
- A budget is part of security here, because strangers can start containers.

## Size

It reserves an eighth of a processor and 512 MiB, and may use up to 2 processors and 2 GiB. You
pay for what is reserved or used, whichever is more, so a quiet server is cheap and a document
still has room.

## Scaling

Modal adds containers as it sees fit. Each has its own limits towards the portals. For one
household or team, one is enough.

## Control the cost

On Modal's Usage & Billing page:

- **Workspace budget:** a hard limit on everything used in a month, counted before the credits. At
  30 USD or less, the credits cover it all.
- **Spend limit:** the most your card is charged in a month. When it is reached, Modal stops what
  would cost more.

How quickly either acts is not stated, so neither is a promise of zero.

## Remove everything

```sh
modal app stop tn-mcp
modal secret delete tn-mcp-token
```

Delete the image from your registry, and `token.env`. A stopped app cannot be started again; the
script makes a new one.

## Sources and review date

- [Prices](https://modal.com/pricing)
- [Modal Servers](https://modal.com/docs/guide/servers)
- [Time limits of web functions](https://modal.com/docs/guide/webhook-timeouts)
- [Sessions](https://modal.com/docs/sdk/py/latest/sessioned)
- [Budgets](https://modal.com/docs/guide/budgets)
- [Existing images](https://modal.com/docs/guide/existing-images)

Last reviewed on 2027-01-02. On that day the options were checked against the command's version
1.7.1, and the image ran as root with these settings and limits on a local machine. Nothing was
deployed at Modal.
