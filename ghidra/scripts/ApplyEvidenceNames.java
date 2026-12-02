// Rename functions from a TSV whose first two columns are an address and a
// name, as ApplyNames does, but also replace a generated slot name
// (Class_<vtable>_vtNN or X_vtNN, from DefineSlotFunctions) and a default
// FUN_ name. A hand-given name stays. A name already taken in the function's
// namespace gets the address appended.
//
// Arguments: NAMES.tsv
//@category OpenRebellion

import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.SourceType;
import ghidra.util.exception.DuplicateNameException;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

public class ApplyEvidenceNames extends GhidraScript {
    private static boolean generated(Function function) {
        String name = function.getName();
        return function.getSymbol().getSource() == SourceType.DEFAULT
            || name.startsWith("FUN_")
            || name.matches("Class_[0-9a-f]{8}_vt[0-9a-f]+")
            || name.matches(".*_vt[0-9a-f]+");
    }

    @Override
    public void run() throws Exception {
        int renamed = 0;
        int kept = 0;
        int missing = 0;
        int suffixed = 0;
        for (String line : Files.readAllLines(new File(getScriptArgs()[0]).toPath(), StandardCharsets.UTF_8)) {
            String[] columns = line.split("\t", -1);
            if (columns.length < 2 || columns[1].isEmpty() || !columns[0].matches("[0-9a-fA-F]{6,8}")) {
                continue;
            }
            Function function = getFunctionAt(toAddr(columns[0]));
            if (function == null) {
                missing++;
            } else if (!generated(function) || function.getName().equals(columns[1])) {
                kept++;
            } else {
                try {
                    function.setName(columns[1], SourceType.USER_DEFINED);
                } catch (DuplicateNameException duplicate) {
                    function.setName(columns[1] + "_" + columns[0], SourceType.USER_DEFINED);
                    suffixed++;
                }
                renamed++;
            }
        }
        println("renamed: " + renamed + " (suffixed " + suffixed + "), kept: " + kept
            + ", no function: " + missing);
    }
}
