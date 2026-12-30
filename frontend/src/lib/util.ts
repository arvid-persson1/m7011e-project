// Helper function that formats seconds into -> x hours x minutes x seconds
export function formatTime(seconds:number) {
    let out = ""
    if (seconds < 0) {
        seconds = -seconds;
        out = "-";
    }
    let hours = Math.floor(seconds/3600);
    let minutes = Math.floor((seconds%3600) / 60);
    if (hours > 0) {
        out += hours + " hour" + (hours > 1 ? "s " : " ");
    }
    if (hours > 0 || minutes > 0) {
        out += minutes + " minute" + (minutes > 1 ? "s " : " ");
    } 
    if (hours == 0) {
        out += Math.floor(seconds)%60 + " second" + (seconds > 1 ? "s" : "");
    }
    return out;
}