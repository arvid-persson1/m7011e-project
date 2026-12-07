// Helper function that formats seconds into -> x hours x minutes x seconds
export function formatTime(seconds:number) {
    let hours = Math.floor(seconds/3600);
    let minutes = Math.floor((seconds%3600) / 60);
    let out = ""
    if (hours > 0) {
        out += hours + " hour" + (hours > 1 ? "s " : " ");
    }
    if (hours > 0 || minutes > 0) {
        out += minutes + " minute" + (minutes > 1 ? "s " : " ");
    } 
    if (hours == 0) {
        out += seconds%60 + " second" + (seconds > 1 ? "s" : "");
    }
    return out;
}