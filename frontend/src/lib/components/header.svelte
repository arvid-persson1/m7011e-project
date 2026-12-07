<div class="headercontainer">
    <header>
        <a href="/" class="logo">Timetracker</a>
        <a href="/group" class="groups">Groups</a>
        <a href="/user/julia" class="profile">Julia</a>
    </header>
</div>

<style>
    .headercontainer{
        background-color: var(--accent-subtle);
        display: flex;
        justify-content: center;
    }
    header > a {
        user-select: none;
        color: black;
        text-decoration: none;
    }
    header > a:hover {
        color: white;
        background-color: black;
    }
    .groups {
        text-align: center;
    }
    .profile {
        text-align: right;
    }
    header {
        display: grid;
        grid-template-columns: 1fr 1fr 1fr;
        font-size: 2em;
        padding: 0.5em;
        max-width: var(--main-width);
        flex-grow: 1;
    }
    
</style>