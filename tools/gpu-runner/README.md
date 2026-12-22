# GPU runner (Azure T4)

A real graphics card for timing the renderer, safe on a public repository. Each GPU job gets a
fresh Azure machine (`Standard_NC4as_T4_v3`: 4 processors, one NVIDIA T4) that runs that one job
and is then deleted. Between jobs there is no machine and nothing to pay.

It is shared with [Bellum Magnum](https://github.com/cmorterud/bellum-magnum), whose
`tools/gpu-runner` set it up and still builds its disk image, and with
[Ferrum Volans](https://github.com/cmorterud/ferrum-volans). These scripts are copies of
theirs, without the parts that set up Azure.

## How a run goes

`.github/workflows/gpu-profile.yml` runs for a pull request with the `gpu-profile` label, and by
hand (Actions, "GPU profile").

1. **guard** (GitHub's machine, no secrets): `guard.mjs` lets through a manual run or a labelled
   pull request *from this repository*. A fork's never starts a machine.
2. **build** (GitHub's, no secrets): the game, from main and from the branch, so that nothing is
   compiled on paid time.
3. **launch** (GitHub's, environment `gpu`): signs in to Azure with no stored password, stops if
   this month's spend has reached the cap, waits up to 50 minutes if another repository is
   using the machine quota (Bellum Magnum waits up to 15 for this one), and
   starts the machine with a runner that takes one job and has a name only this run knows.
4. **profile** (the rented machine): `scripts/gpu_profile.sh`. It has no secrets, no sign-in to
   Azure and a token that can only read this repository, which is public anyway.
5. **teardown** (GitHub's, always): deletes the machine, its network card, its address, and the
   runner.
6. **sweep** (hourly): deletes any machine over 90 minutes old and anything else left behind.
   It lists the machines, network cards and addresses first, and deletes nothing if one of those
   lists fails. The other two repositories' sweeps cover the same machines, Bellum Magnum's every
   half hour.

All three repositories use Azure's resource group `rg-gpu-ci`, for its disk image and its network.
Their sweeps delete any machine there over 90 minutes old, so a job here must stay well under that:
the timing is stopped after 40.

The machine's network refuses every connection from outside. Its disk goes with it, and its SSH key
is thrown away as it is made.

## Setting it up (once)

1. **Azure**: in [Cloud Shell](https://shell.azure.com) (Bash), run `trust-this-repo.sh`. It lets
   this repository's `gpu` environment sign in, changes nothing else, and prints the values for
   step 3. **Do not run Bellum Magnum's `setup-azure.sh` with `GPU_REPO` set to this repository**:
   its entries have fixed names, so it would hand Bellum Magnum's sign-in to this one.
2. **GitHub App**: one for this repository alone, so that a leaked key cannot touch another. No
   webhook, not public, and one permission: Administration, read and write (it registers the
   runner). Install it on this repository only, note its Client ID, and make a private key.
3. **Environment** (Settings, Environments): `gpu`, with any branch allowed so that labelled pull
   requests can use it.
   - variables: `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `AZURE_LOCATION`,
     `GPU_APP_CLIENT_ID`
   - secret: `GPU_APP_KEY`, the whole private key file
4. **Forks** (Settings, Actions, General): require approval for all external contributors.

Until all of it is there, a run says what is missing and rents nothing. Repository variables:
`GPU_RUNNER` = `off` stops it, and `GPU_MONTHLY_CAP` changes the cap (120 dollars).

Anyone who can push a branch here can use the `gpu` environment, as they can already change
everything else in the repository. Nobody else can.

## Costs

$0.768 an hour in Japan West, only while a machine exists: about 20 cents a profile. Azure emails
at 50, 80 and 100% of the monthly budget, and launch refuses to start a machine once the month's
spend, all three repositories together, reaches the cap. Azure's figures run some hours late.
