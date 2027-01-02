# Oracle A1 with Docker Compose

Run the server on a machine that Oracle gives away: 2 Arm processors and 12 GB of memory, with no
end date. Oracle can take a machine back that it finds idle, and a quiet server can look idle, so
this is a good free place and not a guaranteed one.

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

Oracle Cloud keeps some resources free for good, and calls them *Always Free*. One of them is a
virtual machine of the type A1, with Arm processors. This page gets you that machine. From there
it is [the Compose guide](DOCKER-COMPOSE.md), with the two differences that matter on this
machine.

**What was checked, on 2027-01-02.** The files: checked. The image: the ARM image run here under emulation, the Compose files on amd64. A deployment at Oracle: **not made**. Load: not tested. [The table of what was tested](README.md#what-was-tested) compares the guides.

## Who it is for

You want a server that answers at once and costs nothing, you have a payment card for the sign-up,
and you can set it up again if it disappears.

## How it fits together

![A request passes two firewalls before it reaches the machine's containers. The security list of the network must allow ports 80 and 443, and so must the firewall inside the Ubuntu image. Behind them Caddy ends HTTPS and passes the request to the server, as in every Docker Compose deployment.](../../assets/diagrams/hosting-oracle.svg)

## What is free and what is not

Read on 2027-01-02, for an account that stays Always Free:

| Free | How much |
|---|---|
| A1 machines | 2 processors and 12 GB in all, in one or two machines |
| Disk | 200 GB in all, at least 50 per machine |
| Data sent out | 10 TB a month |
| Backups of a disk | 5 |

**The conditions:**

- **Idle machines may be taken back.** Oracle calls a machine idle when over 7 days its processor,
  its network and its memory were all used less than 20 %. This server uses 10 MB at rest, so
  expect to meet all three. What happens to the machine then is not stated.
- **Idle accounts** may be closed after 30 days.
- **There may be no machine to have.** `Out of host capacity` can last for days.
- There is no support and no promise of service.

Do not run programs that only keep the machine busy. It is what the rule is meant to stop.

## Before you start

- A credit card, or a debit card without a PIN. Virtual and prepaid cards are refused. 1 USD is
  held and given back.
- A phone that receives messages.
- A domain name you can change.

## Create the account

Sign up at [oracle.com/cloud/free](https://www.oracle.com/cloud/free/). One account for each person
is allowed.

For 30 days you have 300 USD of credits besides. **Stay within 2 processors and 12 GB during that
time.** If you have more A1 machines when the trial ends, all of them stop.

Do not upgrade to a paid account unless you need to. Until you do, the card cannot be charged.

## Choose a region

You choose the *home region* at sign-up, and it can never be changed. Always Free machines exist only
there. Near Tunisia are Marseille, Milan, Madrid and Frankfurt. Regions with several *availability
domains*, such as Frankfurt, give you more places to try when one has no machine left.

## Install the tools

None on your own computer beside `ssh`, which every system has.

**The network.** In the console, open the navigation menu, then **Networking** and **Virtual cloud
networks**. Choose **Start VCN Wizard**, then **Create VCN with Internet Connectivity**.

**The first firewall.** In the new network, open the **Default Security List** and add two
**Ingress Rules**, leaving *Stateless* unticked:

| Source CIDR | Protocol | Destination port |
|---|---|---|
| `0.0.0.0/0` | TCP | 80 |
| `0.0.0.0/0` | TCP | 443 |

Change the rule for port 22 from `0.0.0.0/0` to your own address, if it does not change.

**The machine.** Open **Compute**, **Instances**, and create one:

| Field | Value |
|---|---|
| Image | Canonical Ubuntu 24.04, not the *Minimal* one |
| Shape | `VM.Standard.A1.Flex`, 2 OCPUs, 12 GB |
| Network | the public subnet of your network, with a public address |
| SSH keys | let it generate a pair, and **save the private key**: Oracle keeps no copy |
| Boot volume | 50 GB or more |

In **Networking**, make a *reserved* public address and give it to the machine, so that a new
machine can have the same one. Then point your domain name at it.

**Log in, and close the door to passwords:**

```sh
chmod 400 ~/Downloads/ssh-key.key
ssh -i ~/Downloads/ssh-key.key ubuntu@THE-ADDRESS
echo 'PasswordAuthentication no' | sudo tee /etc/ssh/sshd_config.d/10-keys-only.conf
sudo systemctl reload ssh
```

**The second firewall** is in the image itself, and closes everything but SSH:

```sh
sudo iptables -L INPUT --line-numbers         # note the number of the REJECT line
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 80 -j ACCEPT
sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 443 -j ACCEPT
sudo netfilter-persistent save
```

Write the number of the `REJECT` line where the commands have 6, so that the new lines come before
it. **Never turn
on `ufw` on this image:** Oracle warns that the machine may not start again.

**Docker:** as in [Install the tools](DOCKER-COMPOSE.md#install-the-tools).

## Get the image

Build it on the machine, as in [the Compose guide](DOCKER-COMPOSE.md#get-the-image). It makes the
Arm image by itself, because the machine is one. 12 GB are plenty for compiling.

## Write the configuration

As in [the Compose guide](DOCKER-COMPOSE.md#write-the-configuration). With 12 GB you can leave
`MCP_MEMORY=2g` as it is.

## Make the tokens

As in [the Compose guide](DOCKER-COMPOSE.md#make-the-tokens).

## Deploy

```sh
cd ~/tunisia-open-data-mcp/examples/deploy/docker
sudo docker compose up -d
sudo docker compose ps
```

## HTTPS and the public name

Caddy gets the certificate, once the name leads to the machine and both firewalls let port 80
through. An Always Free load balancer is not needed for one machine, and would cut a silent
stream after 60 seconds.

## Check the deployment

From your own computer, in a clone of this repository:

```sh
python3 scripts/check-deployment.py https://mcp.example.org --token-file my-token.txt --hold 130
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

## Ask a real question

Give the address and the token to an assistant. In Claude Code:

```sh
claude mcp add --transport http --scope user tn-opendata https://mcp.example.org/mcp \
  --header "Authorization: Bearer $TOKEN"
```

Other assistants take the same two values in their own settings
([examples](../../../examples/README.md)). Then ask: *Which datasets on rainfall does Tunisia
publish? Read one and show me its first rows.* The answer names the catalogue and the file it
read. To read an Excel and a PDF file without an assistant, add `--document` to the command of
the step before: that is the part that needs memory.

## Read the logs

```sh
sudo docker compose logs -f server
```

In the console, the machine's page has graphs of its processor, memory and network, which are the
three figures of the idle rule.

## When something goes wrong

| What you see | Cause | What to do |
|---|---|---|
| `Out of host capacity` | no free machine now | another availability domain, or 1 processor and 6 GB, or try again on other days |
| The browser waits for ever | one of the two firewalls | check the security list, then `sudo iptables -L INPUT --line-numbers` |
| It works, and not after a restart of the machine | the rules were not saved | `sudo netfilter-persistent save` |
| `exec format error` | an x86 image | build on the machine |
| The machine is gone or stopped | the idle rule | start it, or make a new one and [restore](#data-and-backups) |

[The table in the overview](README.md#when-something-goes-wrong) covers what all deployments share.

## Update

As in [the Compose guide](DOCKER-COMPOSE.md#update). For the system:
`sudo apt update && sudo apt upgrade`, and a restart when it asks for one.

## Roll back

As in [the Compose guide](DOCKER-COMPOSE.md#roll-back).

## Data and backups

Because the machine can disappear, keep what you need elsewhere. From your own computer:

```sh
ssh -i ~/Downloads/ssh-key.key ubuntu@THE-ADDRESS \
  'sudo tar -C ~/tunisia-open-data-mcp/examples/deploy/docker -czf - .env secrets' > tn-mcp-backup.tar.gz
chmod 600 tn-mcp-backup.tar.gz
```

On a new machine, do the steps up to [Get the image](#get-the-image), unpack the archive in the
same folder with `sudo tar -xzf`, and start. With the reserved address, no client has to change
anything.

The five free disk backups are in **Block Storage**. They are an addition, in the same account,
and not a replacement.

## Security

What [the Compose guide](DOCKER-COMPOSE.md#security) says, and:

- Two-step sign-in for the Oracle account. Whoever has the account has the machine.
- SSH only from your address, or not at all: Oracle's *Bastion* is free and opens a way in for an
  hour.

## Size

2 processors and 12 GB, all that is free in one machine. Half would be enough for the server, and
the other half then remains for a second machine.

## Scaling

One machine. The rest is in [the Compose guide](DOCKER-COMPOSE.md#scaling).

## Control the cost

While the account is Always Free, nothing can be billed.

If you upgrade, everything above the allowance is. Oracle's budgets only send mail. What stops is
a *quota*. In **Governance**, **Quota Policies**, for the whole account:

```text
zero compute-core quotas in tenancy
set compute-core quota standard-a1-core-count to 2 in tenancy
set compute-memory quota standard-a1-memory-count to 12 in tenancy
```

These lines follow Oracle's examples and were not tried. The limits are counted for each
availability domain, so a region with three would still allow three times as much.

## Remove everything

1. Terminate the machine, and tick **Permanently delete the attached boot volume**. Otherwise the
   disk stays and counts.
2. Delete the reserved address and the disk backups.
3. Delete the network with **Terminate All**.
4. Delete the DNS record.

To close the account, delete the *tenancy*. It is gone after 30 days.

## Sources and review date

- [Always Free resources](https://docs.oracle.com/en-us/iaas/Content/FreeTier/freetier_topic-Always_Free_Resources.htm)
- [Questions about the free tier](https://www.oracle.com/cloud/free/faq/)
- [First machine, step by step](https://docs.oracle.com/en-us/iaas/Content/Compute/tutorials/first-linux-instance/overview.htm)
- [Ubuntu images and their firewall](https://docs.oracle.com/en-us/iaas/Content/Compute/References/images.htm)
- [Quotas](https://docs.oracle.com/en-us/iaas/Content/Quotas/Concepts/quota_policy_syntax.htm)

Last reviewed on 2027-01-02. Oracle's Arm page still names twice the allowance; the page of the
Always Free resources, above, is the one that counts. The Arm image was run on that day under
emulation. Nothing was done at Oracle.
