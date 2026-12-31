# Deployment

Since nbsp is still in its infancy, deploying your own production instance is experimental and may have undiscovered issues. Should you still wish give it a try, we recommend that you look at [how nbsp.party is deployed](https://github.com/bearbearean/nbsp.party) as an example.

The nbsp.party repository contains a set of Ansible playbooks that takes a fresh Debian 13 server and turns it into a running nbsp server.

> [!WARNING]
> It is highly recommended that you read through the entire playbook and all the Ansible roles before running them.

The important things to know are:

1. The [inventory.example.yml](https://github.com/bearbearean/nbsp.party/blob/main/inventory.example.yml) file contains all the Ansible variables used by the various playbooks. A `inventory.yml` needs to be created with all the example details filled in.
2. [The Root Setup playbook](https://github.com/bearbearean/nbsp.party/blob/main/00-root-setup.yml) handles some root user setup tasks. This needs to be run first before trying any other playbooks.
3. Then [the Application Setup playbook](https://github.com/bearbearean/nbsp.party/blob/main/01-application-setup.yml) does everything to set up nbsp itself.

If the Root Setup and Application Setup playbooks both complete successfully then you should have a working production nbsp instance up and running.

There are several other playbooks for setting up additional services (server backups, fail2ban, etc.) and also one for updating nbsp.
