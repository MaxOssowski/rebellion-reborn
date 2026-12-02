// Correct names from a TSV of address, new name, and the name it must have
// now (the fix is skipped when the current name differs).
//
// Arguments: FIXES.tsv
//@category OpenRebellion

import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.SourceType;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

public class ApplyNameFixes extends GhidraScript {
    @Override
    public void run() throws Exception {
        int fixed = 0;
        int skipped = 0;
        for (String line : Files.readAllLines(new File(getScriptArgs()[0]).toPath(), StandardCharsets.UTF_8)) {
            String[] columns = line.split("\t", -1);
            if (columns.length < 3 || !columns[0].matches("[0-9a-fA-F]{6,8}")) {
                continue;
            }
            Function function = getFunctionAt(toAddr(columns[0]));
            if (function == null || !function.getName().equals(columns[2])) {
                println("skipped " + columns[0] + ": now " + (function == null ? "none" : function.getName()));
                skipped++;
                continue;
            }
            function.setName(columns[1], SourceType.USER_DEFINED);
            fixed++;
        }
        println("fixed: " + fixed + ", skipped: " + skipped);
    }
}
