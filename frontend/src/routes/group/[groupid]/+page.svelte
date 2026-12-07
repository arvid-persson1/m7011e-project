<script lang="ts">
    import Header from "#lib/components/header.svelte";
    import Timeline from "#lib/components/timeline.svelte";
    import { Modal, Content, Trigger } from "sv-popup";
    let { data } = $props();

    function createNewTask(event:SubmitEvent) {
        event.preventDefault(); // Stop form from redirecting
        // TODO: send API calls
    }

</script>
<Header/>
<main>
<h1>{data.groupInfo.name}</h1>
<h2>Timeline</h2>
<Timeline groupID={data.groupID} from={Date.now()/1000 - 3600*24} to={Date.now()/1000+3600} />
<div class="actions">
    <Modal basic>
        <Content>
            <h2>Invite created!</h2>
            <p>...Invite link</p>
            <button>Copy link</button>
        </Content>
        <Trigger>
            <button>Invite</button>
        </Trigger>
    </Modal>

    <Modal basic>
        <Content>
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
                    <input type="text" name="emojie" id="emojie" maxlength="1">
                </div>
                <button>Create</button>
            </form>
            
        </Content>
        <Trigger>
            <button>New task</button>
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
