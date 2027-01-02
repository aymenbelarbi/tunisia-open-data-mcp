# Render Free

Put the server online for a few hours, to show it to someone, without a card. Render itself says
not to use free services for production, and may suspend one that asks other sites a lot, which is
what this server does.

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

Render runs a container from a registry and gives it an HTTPS address. A *free web service* has a
tenth of a processor and 512 MB, and sleeps after 15 minutes without a request. The file is
[`examples/deploy/render/render.yaml`](../../../examples/deploy/render/render.yaml).

**What was checked, on 2027-01-02.** The files: checked against Render's reference. The image: run here with the settings and limits of these files. A deployment at Render: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You want to try the server from a hosted assistant today, and throw it away after. For anything
that lasts, take [another guide](README.md#which-guide).

## How it fits together

![An assistant sends its request over HTTPS to Render. If the service has been used in the last fifteen minutes, the request reaches the server on port 8080. If it is asleep, Render starts it first, which takes about a minute, and the request waits. The whole service has 512 MB of memory and no disk that lasts.](../../assets/diagrams/hosting-render.svg)

## What is free and what is not

Read on 2027-01-02, for a workspace on the Hobby plan:

| Every month | Free | At the limit, without a card |
|---|---|---|
| Hours of free services | 750 | suspended until next month |
| Data sent out, questions to the portals included | 5 GB | suspended until next month |
| Build minutes | 500, and none are used here | no new builds |

**Do not add a card for this.** Without one nothing can be billed. With one, data above 5 GB costs
0.15 USD per GB, and the spend limit does not cover it.

## Before you start

- An image for x86 in a public registry ([how](CONTAINER-IMAGE.md#put-it-into-a-registry)).
- A repository of your own at GitHub, GitLab or Bitbucket, empty, private if you like. Render
  reads one file from it.

## Create the account

Sign up at [render.com](https://render.com/), best with the account that has the repository. No card
is asked for.

## Choose a region

`frankfurt`, which the file has, is the nearest. The region cannot be changed later.

## Install the tools

None beside Docker and Rust, to build the image. Render's own command is optional: version 2.7.0
or later checks the file with `render blueprints validate render.yaml`.

## Get the image

Build for x86 and push, as in
[Put it into a registry](CONTAINER-IMAGE.md#put-it-into-a-registry):

```sh
./scripts/build-image.sh --build --arch amd64 --only tn-opendata-mcp \
  --image ghcr.io/YOUR-GITHUB-NAME/tunisia-open-data-mcp --version trial --push
```

Make the package public, and copy the digest it prints.

## Write the configuration

Copy `render.yaml` to the top of your repository, put your image into the line marked `EDIT ME`,
commit and push. The lines worth knowing:

| In the file | Why |
|---|---|
| `plan: free` | without it Render makes a paid service |
| `PORT: "8080"` | Render otherwise expects port 10000. The image listens on 8080 |
| `RENDER_EXTERNAL_HOSTNAME` | the name Render gives you, which can carry letters you did not choose |
| `TN_MCP_LEGACY_SESSIONS: "0"` | a service that slept remembers nobody |
| `TN_MCP_MAX_IN_FLIGHT: "4"` | 512 MB in all |

## Make the tokens

Render makes it, because of `generateValue: true`. Read it in the dashboard, in the service's
environment settings. It ends in `=`, which belongs to it.

Here it is a variable and not a file. Render's secret files can be read only by a group that the
image's user is not in.

## Deploy

1. In the dashboard, create a new **Blueprint** and choose your repository.
2. Look at what it will create: one web service, plan free. Apply it.
3. Wait until the service says it is live. The first time takes a minute or two.

## HTTPS and the public name

HTTPS comes with the address, `https://NAME.onrender.com`. For a name of your own, add it in the
dashboard, and replace the `fromService` block of `TN_MCP_ALLOWED_HOSTS` with
`value: NAME.onrender.com,mcp.example.org`.

## Check the deployment

Save the token in a file `my-token.txt`. From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://NAME.onrender.com --token-file my-token.txt --wait 120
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

`--wait 120` gives a sleeping service time to start.

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://NAME.onrender.com/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

## Read the logs

In the dashboard, on the service's page under **Logs**. With Render's command:

```sh
render logs --resources THE-SERVICE-ID --tail
```

Logs are kept for 7 days.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| The first answer takes a minute | it slept | normal here |
| The deployment fails and says no port was found | `PORT` is missing | keep the line |
| The image cannot be pulled | it is private, or for Arm only | make it public, build with `--arch amd64` |
| The service restarts while it reads a document | 512 MB are used up | no remedy here. Take a place with 2 GB |
| `suspended` | the hours, the 5 GB, or too many requests to other sites | wait for next month, or take another place |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

Push the new image, put its digest into `render.yaml`, commit and push. Render does not watch the
registry.

## Roll back

On the service's page, choose an earlier deployment and roll back. Render fetches the old image
again, so do not delete it from the registry.

## Data and backups

The disk is emptied at every restart and every sleep. Nothing of this server is lost by that.
Do not run the statistics server here: it would read its catalogue again after every sleep.

## Security

- The address is public. The token is the lock, and Render made it with 256 random bits.
- Whoever can open your Render workspace can read the token.
- The repository holds no secret.

## Size

512 MB and a tenth of a processor, and no way to have more for free. Searching and reading small
files works. A large Excel or PDF file may need 512 MiB for itself alone: then the service is
stopped and starts again. The real files measured so far needed up to 263 MiB.

## Scaling

None. A free service has one copy.

## Control the cost

Without a card there is nothing to control. Two free services together use up the 750 hours before
the month ends.

Do not have another site call the service every few minutes to keep it awake. It uses up your
hours, and the traffic counts.

## Remove everything

1. Delete the service's block from `render.yaml`, commit and push. Otherwise the next push would
   create the service again.
2. In the dashboard, delete the service, then the Blueprint.
3. Delete the repository and the image.

## Sources and review date

- [Free services](https://render.com/docs/free)
- [The file `render.yaml`](https://render.com/docs/blueprint-spec)
- [Ports](https://render.com/docs/web-services#port-binding)
- [Deploying an image](https://render.com/docs/deploying-an-image)
- [Prices](https://render.com/pricing)

Last reviewed on 2027-01-02. On that day the image ran with these settings in 512 MB on a local
machine and read a small Excel and a small PDF file. Nothing was deployed at Render.
