<script lang="ts">
    import { apiCall, Method } from "#lib/api.js";
    import Timeline from "#lib/components/timeline.svelte";
    import { Modal, Content, Trigger } from "sv-popup";
    import { HOST_URL } from "$app/env/public";
    import Errormsg from "#lib/components/errormsg.svelte";
    import Callstatus from "#lib/components/callstatus.svelte";
    import { onMount } from "svelte";
    
    let { data } = $props();
    let creatingInvite = $state<Promise<any>>();
    let inviteLink = $state<string>("");
    let inviteButtonText = $state<string>("Copy link");
    let creatingTask = $state<Promise<any>>();
    let myRole = $derived(data.memberTable[data.userID].role);

    function createNewTask(event:SubmitEvent) {
        event.preventDefault(); // Stop form from redirecting
        const formData = new FormData(event.target as HTMLFormElement);

        // General dict type
        const body:{[key:string]:string} = {
            group_id: data.groupID
        };
        // Add the name, color and emoji fields from the form
        for (let field of formData) {
            const [key, value] = field;
            body[key] = value as string;
        }
        body.color = body.color.replace("#",""); // api expects color code without #
        creatingTask = apiCall(`/task`,Method.POST,JSON.stringify(body))
    }

    async function createInvite() {
        inviteButtonText = "Copy link"
        creatingInvite = apiCall(`/group/${data.groupID}/invite`,Method.POST).then((id) => {
            inviteLink = HOST_URL + "/join/" + id;
        });
    }

    function copyInvite() {
        navigator.clipboard.writeText(inviteLink);
        inviteButtonText = "Invite copied!"
    }

</script>

<svelte:head>
    <title>{data.groupInfo.name} Timetracker</title>
</svelte:head>

<main>
<h1>{data.groupInfo.name}</h1>
<h2>Timeline</h2>
<Timeline endpoint={{groupID: data.groupID}} from={Date.now()/1000 - 3600*24} to={Date.now()/1000+3600} members={data.memberTable} />
<div class="actions">
    <Modal basic>
        <Content>
            {#await creatingInvite}
                <p>Creating invite...</p>
            {:then inviteid}
                {#if inviteLink}
                    <h2>Invite created!</h2>
                    <p>{inviteLink}</p>
                    <button onclick={copyInvite}>{inviteButtonText}</button>
                {/if}
            {:catch err}
                <Errormsg msg={err}></Errormsg>
            {/await}
        </Content>
        <Trigger>
            {#if myRole == "Admin"}
                <button onclick={createInvite}>Invite</button>
            {:else}    
                <button onclick={createInvite} disabled title="You need to be an admin to create invites">Invite</button>
            {/if}
        </Trigger>
    </Modal>

    <Modal basic>
        <Content>
            {#snippet taskForm()}
                <form action="" onsubmit={createNewTask}>
                    <h2>Create new task</h2>
                    <div>
                        <label for="text">Name of task</label>
                        <input type="text" name="name" id="name">
                    </div>
                    <div>
                        <label for="color">Task color</label>
                        <input type="color" name="color" id="color">
                    </div>
                    <div>
                        <label for="emojie">Task emojie</label>
                        <!--Emojies are two chars wide-->
                        <input type="text" name="emoji" id="emoji" maxlength="2">
                    </div>
                    <button>Create</button>
                </form>
            {/snippet}

            <Callstatus promise={creatingTask} loadingMessage="Creating task..." successMessage="Task created!" content={taskForm}></Callstatus>
            
        </Content>
        <Trigger>
            {#if myRole == "Admin"}
                <button onclick={createInvite}>New task</button>
            {:else}    
                <button onclick={createInvite} disabled title="You need to be an admin to create tasks">New task</button>
            {/if}
        </Trigger>
    </Modal>
    <Modal basic>
        <Content>
            <h2>Are you sure you want to leave?</h2>
            <button class="redbutton">Yes</button>
            <button>Cancel</button>
        </Content>
        <Trigger>
            <button class="redbutton">Leave group</button>
        </Trigger>
    </Modal>
    
</div>
</main>

<style>
    form {
        display: flex;
        flex-direction: column;
        font-size: larger;
        gap: var(--padding-m);
    }
    form > div {
        display: flex;
        flex-direction: column;    
    }
    input {
        font-size: larger;
    }
    .actions {
        margin-top: var(--padding-l);
        display: flex;
        gap: var(--padding-m);
    }
</style>
